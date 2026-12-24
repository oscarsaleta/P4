//! Built-in canonical example projects matching the P4 benchmark suite.

use crate::project::{
    ParamSpec, Project, RegionAssignment, SeparatingCurveSpec, StudySettings, VectorFieldSpec,
};

pub fn builtin_examples() -> Vec<Project> {
    vec![
        Project {
            name: "Linear Saddle".to_owned(),
            vector_fields: vec![VectorFieldSpec {
                xdot: "x".to_owned(),
                ydot: "-y".to_owned(),
                gcf: "0".to_owned(),
                params: Vec::new(),
            }],
            study: StudySettings {
                test_sep: true,
                ..StudySettings::default()
            },
            ..Project::default()
        },
        Project {
            name: "Lotka–Volterra".to_owned(),
            vector_fields: vec![VectorFieldSpec {
                xdot: "x*(1 - y)".to_owned(),
                ydot: "y*(x - 1)".to_owned(),
                gcf: "0".to_owned(),
                params: Vec::new(),
            }],
            ..Project::default()
        },
        Project {
            name: "Van der Pol (Limit Cycle)".to_owned(),
            vector_fields: vec![VectorFieldSpec {
                xdot: "y".to_owned(),
                ydot: "mu*(1 - x^2)*y - x".to_owned(),
                gcf: "0".to_owned(),
                params: vec![ParamSpec {
                    label: "mu".to_owned(),
                    value: "0.2".to_owned(),
                }],
            }],
            ..Project::default()
        },
        Project {
            name: "Bautin Weak Focus (Order 3)".to_owned(),
            vector_fields: vec![VectorFieldSpec {
                xdot: "-y - 2*x^2 + 2*x*y + y^2".to_owned(),
                ydot: "x + x^2 - x*y - y^2".to_owned(),
                gcf: "0".to_owned(),
                params: Vec::new(),
            }],
            study: StudySettings {
                weakness_level: 3,
                ..StudySettings::default()
            },
            ..Project::default()
        },
        Project {
            name: "Cusp (Blow-up)".to_owned(),
            vector_fields: vec![VectorFieldSpec {
                xdot: "y".to_owned(),
                ydot: "x^2".to_owned(),
                gcf: "0".to_owned(),
                params: Vec::new(),
            }],
            ..Project::default()
        },
        Project {
            name: "Piecewise Filippov Circle".to_owned(),
            vector_fields: vec![
                VectorFieldSpec {
                    xdot: "x - y".to_owned(),
                    ydot: "x + y".to_owned(),
                    gcf: "0".to_owned(),
                    params: Vec::new(),
                },
                VectorFieldSpec {
                    xdot: "-x - y".to_owned(),
                    ydot: "x - y".to_owned(),
                    gcf: "0".to_owned(),
                    params: Vec::new(),
                },
            ],
            separating_curves: vec![SeparatingCurveSpec {
                expr: "x^2 + y^2 - 1".to_owned(),
                num_points: 400,
            }],
            vf_regions: vec![
                RegionAssignment {
                    index: 0,
                    signs: vec![-1],
                },
                RegionAssignment {
                    index: 1,
                    signs: vec![1],
                },
            ],
            ..Project::default()
        },
    ]
}
