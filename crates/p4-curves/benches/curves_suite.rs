use criterion::{black_box, criterion_group, criterion_main, Criterion};
use p4_curves::{trace_implicit_f64, TraceConfig};
use p4_poly::parser::parse_poly2_exact;

fn bench_curves(c: &mut Criterion) {
    let cases = [
        ("circle", "x^2 + y^2 - 1"),
        ("lemniscate", "(x^2 + y^2)^2 - 2*(x^2 - y^2)"),
        ("nodal_cubic", "y^2 - x^2*(x + 1)"),
        ("tacnode", "y^2 - x^4"),
        ("deg6_curve", "x^6 + y^6 - 3*x^2*y^2 - 0.5"),
    ];
    let cfg = TraceConfig::with_bounds(-2.0, 2.0, -2.0, 2.0);
    for (name, expr) in cases {
        let f = parse_poly2_exact(expr).unwrap().to_f64();
        c.bench_function(&format!("trace_{name}"), |b| {
            b.iter(|| black_box(trace_implicit_f64(&f, &cfg).unwrap().len()));
        });
    }
}

criterion_group!(benches, bench_curves);
criterion_main!(benches);
