#![forbid(unsafe_code)]

//! WASM-safe P4 project schema, legacy `.inp` importer, example library,
//! and stateful interactive study session.

pub mod error;
pub mod examples;
pub mod inp;
pub mod project;
pub mod scene;
pub mod session;

pub use error::EngineError;
pub use examples::builtin_examples;
pub use inp::import_inp;
pub use p4_ode::SectionSpace;
pub use project::{
    ColorPalette, IntegrationSettings, ParamSpec, Project, RegionAssignment, SeparatingCurveSpec,
    StudyMode, StudySettings, VectorFieldSpec, ViewKind, ViewSettings, PROJECT_FORMAT_VERSION,
};
pub use scene::{
    AutoPortraitDto, BendixsonDulacDto, CrossingDto, DirectionArrowDto, LimitCycleDto,
    LimitCycleSearchDto, OrbitDto, PoincareHopfDto, PolylineDto, ReturnMapSampleDto,
    SaddleConnectionDto, SceneSnapshot, SeparatrixBranchInfo, SeparatrixUpdateDto, SingularityDto,
    StudyResult,
};
pub use session::Session;
