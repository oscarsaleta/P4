use criterion::{black_box, criterion_group, criterion_main, Criterion};
use p4_poly::parser::parse_poly2_exact;
use p4_poly::{CompiledVf2, Vf2};

fn make_vf(p: &str, q: &str) -> Vf2<f64> {
    Vf2 {
        p: parse_poly2_exact(p).unwrap().to_f64(),
        q: parse_poly2_exact(q).unwrap().to_f64(),
    }
}

fn bench_poly_eval(c: &mut Criterion) {
    let cases = [
        ("deg2", "-y - 2*x^2 + 2*x*y + y^2", "x + x^2 - x*y - y^2"),
        (
            "deg4",
            "y + x^4 - 3*x^2*y^2 + 0.5*y^4 - x",
            "-x + x^3*y - y^3 + 0.2*x^4 - y^4",
        ),
        (
            "deg7",
            "x^7 - 3*x^5*y^2 + 2*x^3*y^4 - y^7 + x^4*y - 0.5*x*y^3 + x - y",
            "y^7 + 4*x^4*y^3 - 5*x^2*y^5 + x^6*y - 2*x^2*y + y - x",
        ),
    ];

    let xs = [0.37, -0.82, 1.15, -1.43];
    let ys = [-0.51, 0.93, -1.07, 0.64];

    for (name, ps, qs) in cases {
        let vf = make_vf(ps, qs);
        let compiled = CompiledVf2::compile(&vf);
        let mut group = c.benchmark_group(format!("poly_eval_{name}"));

        group.bench_function("sparse_poly2_pair", |b| {
            b.iter(|| {
                let mut acc = 0.0;
                for i in 0..4 {
                    let x = black_box(xs[i]);
                    let y = black_box(ys[i]);
                    acc += vf.p.eval(&x, &y) + vf.q.eval(&x, &y);
                }
                black_box(acc)
            });
        });

        group.bench_function("compiled_eval_pair", |b| {
            b.iter(|| {
                let mut acc = 0.0;
                for i in 0..4 {
                    let [p, q] = compiled.eval_pair(black_box(xs[i]), black_box(ys[i]));
                    acc += p + q;
                }
                black_box(acc)
            });
        });

        group.bench_function("compiled_eval_batch_4", |b| {
            b.iter(|| {
                let (bp, bq) = compiled.eval_batch_4(black_box(xs), black_box(ys));
                black_box(bp[0] + bp[1] + bp[2] + bp[3] + bq[0] + bq[1] + bq[2] + bq[3])
            });
        });

        group.finish();
    }
}

criterion_group!(benches, bench_poly_eval);
criterion_main!(benches);
