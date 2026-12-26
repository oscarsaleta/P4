#![forbid(unsafe_code)]

//! Pure-Rust, WASM-safe publication exporter for P4 phase portraits.
//!
//! Consumes immutable [`ExportScene`] snapshots and emits vector **SVG**,
//! vector **PDF 1.4**, **TikZ/PGFPlots**, and HiDPI **PNG** with identical
//! styling across browser, desktop, and CLI workflows.

pub mod geometry;
pub mod pdf;
pub mod png;
pub mod svg;
pub mod tikz;

use p4_engine::{
    ColorPalette, DirectionArrowDto, LimitCycleDto, OrbitDto, PolylineDto, SaddleConnectionDto,
    SceneSnapshot, StudyResult, ViewSettings,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use geometry::ExportCamera;

/// Supported output formats for [`render`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Svg,
    Pdf,
    Tikz,
    Png,
}

impl ExportFormat {
    /// Parse a format string (`"svg"`, `"pdf"`, `"tikz"`, `"tex"`, `"png"`).
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "svg" => Some(Self::Svg),
            "pdf" => Some(Self::Pdf),
            "tikz" | "tex" | "pgf" | "latex" => Some(Self::Tikz),
            "png" => Some(Self::Png),
            _ => None,
        }
    }

    /// Infer export format from a file path extension.
    pub fn from_extension(ext: &str) -> Option<Self> {
        Self::parse(ext.trim_start_matches('.'))
    }

    /// Canonical file extension (without leading dot).
    pub fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Pdf => "pdf",
            Self::Tikz => "tex",
            Self::Png => "png",
        }
    }

    /// Canonical MIME type.
    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Svg => "image/svg+xml;charset=utf-8",
            Self::Pdf => "application/pdf",
            Self::Tikz => "text/x-tex;charset=utf-8",
            Self::Png => "image/png",
        }
    }
}

/// Errors produced during scene validation or rendering.
#[derive(Debug, Error)]
pub enum ExportError {
    #[error("invalid export dimensions: {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("non-finite export camera: cx={cx}, cy={cy}, scale={scale}")]
    InvalidCamera { cx: f64, cy: f64, scale: f64 },
    #[error("invalid line scale: {0}")]
    InvalidLineScale(f64),
    #[error("invalid color hex string: '{0}'")]
    InvalidColor(String),
    #[error("unsupported export format: '{0}'")]
    UnsupportedFormat(String),
}

/// Immutable scene graph snapshot ready for export.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportScene {
    pub study: Option<StudyResult>,
    pub orbits: Vec<OrbitDto>,
    pub separatrices: Vec<OrbitDto>,
    pub arbitrary_curves: Vec<PolylineDto>,
    pub isoclines: Vec<PolylineDto>,
    pub limit_cycles: Vec<LimitCycleDto>,
    pub direction_field: Vec<DirectionArrowDto>,
    pub connections: Vec<SaddleConnectionDto>,
    pub view: ViewSettings,
    pub palette: ColorPalette,
}

impl ExportScene {
    /// Build an export scene from a [`SceneSnapshot`] returned by `Session::project_full_scene`.
    pub fn from_snapshot(
        snap: SceneSnapshot,
        view: ViewSettings,
        palette: ColorPalette,
        direction_field: Vec<DirectionArrowDto>,
    ) -> Self {
        Self {
            study: Some(snap.study),
            orbits: snap.orbits,
            separatrices: snap.separatrices,
            arbitrary_curves: snap.arbitrary_curves,
            isoclines: snap.isoclines,
            limit_cycles: snap.limit_cycles,
            direction_field,
            connections: snap.connections,
            view,
            palette,
        }
    }

    pub(crate) fn is_piecewise(&self) -> bool {
        self.study.as_ref().is_some_and(|st| {
            st.separating_curves
                .iter()
                .any(|c| c.filippov_mode.is_some())
                || st
                    .singularities
                    .iter()
                    .any(|s| s.kind == "pseudo_equilibrium" || s.kind == "fold_point")
        })
    }

    pub(crate) fn has_sing_inf(&self) -> bool {
        self.study.as_ref().is_some_and(|st| st.sing_inf)
    }
}

/// Configurable rendering options shared across all export formats.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportOptions {
    pub width: u32,
    pub height: u32,
    pub include_legend: bool,
    pub include_axes: bool,
    pub include_frame: bool,
    pub show_flow_arrows: bool,
    pub line_scale: f64,
    pub png_scale: u8,
    pub camera: Option<ExportCamera>,
    pub title: Option<String>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            width: 800,
            height: 600,
            include_legend: false,
            include_axes: true,
            include_frame: true,
            show_flow_arrows: true,
            line_scale: 1.0,
            png_scale: 2,
            camera: None,
            title: None,
        }
    }
}

/// Validated rendering geometry computed once per export invocation.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedLayout {
    pub width: f64,
    pub height: f64,
    pub total_height: f64,
    pub legend: Option<geometry::LegendLayout>,
    pub cam: ExportCamera,
    pub line_scale: f64,
    pub png_scale: u32,
}

impl ExportOptions {
    pub(crate) fn resolve(&self, scene: &ExportScene) -> Result<ResolvedLayout, ExportError> {
        let view = &scene.view;
        if self.width < 100 || self.height < 100 || self.width > 8192 || self.height > 8192 {
            return Err(ExportError::InvalidDimensions {
                width: self.width,
                height: self.height,
            });
        }
        if !self.line_scale.is_finite() || self.line_scale <= 0.0 {
            return Err(ExportError::InvalidLineScale(self.line_scale));
        }
        let width = self.width as f64;
        let height = self.height as f64;
        let cam = match self.camera {
            Some(c) => c,
            None => {
                if view.kind != p4_engine::ViewKind::Disc
                    && (!view.x_min.is_finite()
                        || !view.x_max.is_finite()
                        || !view.y_min.is_finite()
                        || !view.y_max.is_finite()
                        || view.x_max <= view.x_min
                        || view.y_max <= view.y_min)
                {
                    return Err(ExportError::InvalidCamera {
                        cx: view.x_min * 0.5 + view.x_max * 0.5,
                        cy: view.y_min * 0.5 + view.y_max * 0.5,
                        scale: 0.0,
                    });
                }
                ExportCamera::default_for(width, height, view)
            }
        };
        if !cam.cx.is_finite() || !cam.cy.is_finite() || !cam.scale.is_finite() || cam.scale <= 0.0
        {
            return Err(ExportError::InvalidCamera {
                cx: cam.cx,
                cy: cam.cy,
                scale: cam.scale,
            });
        }
        let legend = self.include_legend.then(|| {
            geometry::layout_legend_for(
                &scene.palette,
                scene.is_piecewise(),
                scene.has_sing_inf(),
                width,
            )
        });
        let legend_height = legend.as_ref().map_or(0.0, |l| l.height);
        let png_scale = u32::from(self.png_scale.clamp(1, 4));
        Ok(ResolvedLayout {
            width,
            height,
            total_height: height + legend_height,
            legend,
            cam,
            line_scale: self.line_scale.clamp(0.25, 4.0),
            png_scale,
        })
    }
}

/// Render `scene` to a self-contained vector SVG string.
pub fn render_svg(scene: &ExportScene, options: &ExportOptions) -> Result<String, ExportError> {
    svg::render_svg(scene, options)
}

/// Render `scene` to a vector PDF 1.4 byte stream.
pub fn render_pdf(scene: &ExportScene, options: &ExportOptions) -> Result<Vec<u8>, ExportError> {
    pdf::render_pdf(scene, options)
}

/// Render `scene` to a standalone TikZ / LaTeX snippet.
pub fn render_tikz(scene: &ExportScene, options: &ExportOptions) -> Result<String, ExportError> {
    tikz::render_tikz(scene, options)
}

/// Render `scene` to a HiDPI PNG byte stream using pure-Rust rasterization.
pub fn render_png(scene: &ExportScene, options: &ExportOptions) -> Result<Vec<u8>, ExportError> {
    png::render_png(scene, options)
}

/// Render `scene` to bytes in the requested [`ExportFormat`].
pub fn render(
    scene: &ExportScene,
    options: &ExportOptions,
    format: ExportFormat,
) -> Result<Vec<u8>, ExportError> {
    match format {
        ExportFormat::Svg => Ok(render_svg(scene, options)?.into_bytes()),
        ExportFormat::Pdf => render_pdf(scene, options),
        ExportFormat::Tikz => Ok(render_tikz(scene, options)?.into_bytes()),
        ExportFormat::Png => render_png(scene, options),
    }
}
