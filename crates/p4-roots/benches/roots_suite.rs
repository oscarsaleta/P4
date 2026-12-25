use criterion::{black_box, criterion_group, criterion_main, Criterion};
use p4_poly::parser::parse_poly2_exact;
use p4_roots::{
    solve_bivariate_krawczyk, solve_bivariate_rbig, solve_bivariate_rur_rbig, KrawczykConfig,
};

fn bench_roots(c: &mut Criterion) {
    let cases = [
        ("deg2_circle_line", "x^2 + y^2 - 1", "y - x", 2.0),
        ("deg4_quartic", "x^4 + y^4 - 17", "x^2 - y^2 - 3", 5.0),
        (
            "deg5_factorized",
            "(x^2 + y^2 - 1)*(x^3 - x - y)",
            "y - 3/10*x - 1/10",
            2.0,
        ),
        (
            "deg7_cheb",
            "36*y - x*(x^2 - 1)*(x^2 - 4)*(x^2 - 9)",
            "y - 1/100*x",
            5.0,
        ),
    ];

    for (name, ps, qs, bound) in cases {
        let p_r = parse_poly2_exact(ps).unwrap();
        let q_r = parse_poly2_exact(qs).unwrap();
        let p_f = p_r.to_f64();
        let q_f = q_r.to_f64();
        let cfg = KrawczykConfig {
            x_min: -bound,
            x_max: bound,
            y_min: -bound,
            y_max: bound,
            tol: 1e-12,
            ..KrawczykConfig::default()
        };
        let mut group = c.benchmark_group(format!("roots_{name}"));
        group.bench_function("krawczyk", |b| {
            b.iter(|| black_box(solve_bivariate_krawczyk(&p_f, &q_f, &cfg).unwrap().len()));
        });
        if name != "deg7_cheb" {
            group.bench_function("exact_rur", |b| {
                b.iter(|| black_box(solve_bivariate_rur_rbig(&p_r, &q_r, 12, 50).unwrap()));
            });
            group.bench_function("exact_bivariate", |b| {
                b.iter(|| black_box(solve_bivariate_rbig(&p_r, &q_r, 12, 50).unwrap().len()));
            });
        }
        group.finish();
    }
}

criterion_group!(benches, bench_roots);
criterion_main!(benches);
