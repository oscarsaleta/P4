use criterion::{black_box, criterion_group, criterion_main, Criterion};
use p4_analysis::{study_vector_field_rbig, StudyConfig, StudyType};
use p4_ode::{
    find_limit_cycles, plot_all_separatrices, rk78_step, Compactification, CompiledSystem,
    Dop853Stepper, IntParams, LimitCycleConfig, PiecewiseSystem,
};
use p4_poly::parser::parse_poly2_exact;
use p4_poly::{Poly2, Vf2};

fn make_sys(p: &str, q: &str) -> CompiledSystem {
    let vf = Vf2 {
        p: parse_poly2_exact(p).unwrap().to_f64(),
        q: parse_poly2_exact(q).unwrap().to_f64(),
    };
    CompiledSystem::compile(
        PiecewiseSystem::single(vf.clone(), vf, Poly2::from_scalar(1.0)),
        Compactification::default(),
    )
    .unwrap()
}

fn bench_integrators(c: &mut Criterion) {
    let systems: [(&str, &str, &str, [f64; 2]); 5] = [
        ("harmonic_deg1", "-y", "x", [1.0, 0.0]),
        ("lotka_volterra_deg2", "x*(1 - y)", "y*(x - 1)", [1.5, 0.8]),
        ("van_der_pol_deg3", "y", "0.2*(1 - x^2)*y - x", [1.8, 0.0]),
        (
            "poly_deg5",
            "-y - 0.05*x*(x^2 + y^2)^2",
            "x - 0.05*y*(x^2 + y^2)^2",
            [0.8, 0.2],
        ),
        (
            "poly_deg7",
            "-y - 0.01*x*(x^2 + y^2)^3",
            "x - 0.01*y*(x^2 + y^2)^3",
            [0.8, 0.2],
        ),
    ];

    for (name, ps, qs, y0) in systems {
        let sys = make_sys(ps, qs);
        let mut group = c.benchmark_group(format!("ode_{name}"));

        group.bench_function("rk78_T20", |b| {
            b.iter(|| {
                let mut y = black_box(y0);
                let mut t = 0.0_f64;
                let mut h = 0.05;
                while t < 20.0 {
                    let cap = (20.0 - t).min(0.5);
                    if h > cap {
                        h = cap;
                    }
                    t += rk78_step(
                        &|s| sys.eval_chart(p4_analysis::ChartKind::R2, s, 0, true),
                        &mut y,
                        &mut h,
                        1e-8,
                        0.5,
                        1e-9,
                    )
                    .unwrap();
                }
                black_box(y)
            });
        });

        group.bench_function("dop853_T20", |b| {
            b.iter(|| {
                let mut stepper = Dop853Stepper::new();
                let mut deriv =
                    |s: [f64; 2]| sys.eval_chart(p4_analysis::ChartKind::R2, s, 0, true);
                let mut y = black_box(y0);
                let mut t = 0.0_f64;
                let mut h = 0.05;
                while t < 20.0 {
                    let cap = (20.0 - t).min(0.5);
                    if h > cap {
                        h = cap;
                    }
                    t += stepper
                        .step(&mut deriv, &mut y, &mut h, 1e-8, 0.5, 1e-9)
                        .unwrap()
                        .h_taken;
                }
                black_box((y, stepper.rhs_evals))
            });
        });

        group.finish();
    }
}

fn bench_batch_ops(c: &mut Criterion) {
    // Limit-cycle grid sweep (Van der Pol)
    let vdp = make_sys("y", "0.2*(1 - x^2)*y - x");
    let lc_cfg = LimitCycleConfig {
        p0: [1.0, 0.0],
        p1: [3.2, 0.0],
        grid_samples: 32,
        max_steps_per_return: 4000,
        tol: 1e-6,
        ..LimitCycleConfig::default()
    };
    let params = IntParams {
        max_points: 600,
        h_max: 0.1,
        tolerance: 1e-8,
        ..IntParams::default()
    };
    c.bench_function("limit_cycle_sweep_vdp_32", |b| {
        b.iter(|| black_box(find_limit_cycles(&vdp, &lc_cfg, &params).unwrap().len()));
    });

    // Multi-saddle separatrix tracing
    let p = parse_poly2_exact("y").unwrap();
    let q = parse_poly2_exact("x^3 - x").unwrap();
    let study = study_vector_field_rbig(
        &p,
        &q,
        None,
        &StudyType::FiniteOnly,
        &StudyConfig::default(),
    )
    .unwrap();
    let sys_duff = make_sys("y", "x^3 - x");
    c.bench_function("all_separatrices_duffing_2saddles", |b| {
        b.iter(|| {
            black_box(
                plot_all_separatrices(&sys_duff, &study.finite_singularities, &params)
                    .unwrap()
                    .len(),
            )
        });
    });
}

criterion_group!(benches, bench_integrators, bench_batch_ops);
criterion_main!(benches);
