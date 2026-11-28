use calcy_core::{
    AngleMode, Environment, EvalConfig, NumericMode, evaluate, evaluate_f64, lex, parse,
};
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn bench_frontend(c: &mut Criterion) {
    let expr = "x = 2 * sin(pi / 4)^2 + sqrt(144) - (3 + 4) * 5! / 6";
    c.bench_function("lex_scientific_expr", |b| {
        b.iter(|| lex(black_box(expr)).expect("lex"));
    });
    c.bench_function("parse_scientific_expr", |b| {
        b.iter(|| parse(black_box(expr)).expect("parse"));
    });
}

fn bench_standard_and_advanced_eval(c: &mut Criterion) {
    c.bench_function("eval_standard_trig", |b| {
        let mut env = Environment::new();
        b.iter(|| {
            evaluate_f64(
                black_box("sin(1.2)^2 + cos(1.2)^2"),
                &mut env,
                AngleMode::Rad,
            )
            .expect("eval")
        });
    });

    c.bench_function("eval_bigfloat_50_digits_pi_sin", |b| {
        let mut env = Environment::new();
        let cfg = EvalConfig {
            angle_mode: AngleMode::Rad,
            numeric_mode: NumericMode::BigFloat,
            precision: 50,
        };
        b.iter(|| evaluate(black_box("sin(pi / 6) + sqrt(2)"), &mut env, cfg).expect("bf"));
    });

    c.bench_function("eval_rational_series", |b| {
        let mut env = Environment::new();
        let cfg = EvalConfig {
            angle_mode: AngleMode::Rad,
            numeric_mode: NumericMode::Rational,
            precision: 12,
        };
        b.iter(|| {
            evaluate(black_box("1/2 + 1/3 + 1/5 + 1/7 + 0.125"), &mut env, cfg).expect("rat")
        });
    });

    c.bench_function("eval_complex_trig", |b| {
        let mut env = Environment::new();
        let cfg = EvalConfig {
            angle_mode: AngleMode::Rad,
            numeric_mode: NumericMode::Complex,
            precision: 12,
        };
        b.iter(|| evaluate(black_box("sin(1 + 2i) * exp(0.5 - i)"), &mut env, cfg).expect("cmp"));
    });

    c.bench_function("eval_matrix_3x3_inv_and_det", |b| {
        let mut env = Environment::new();
        b.iter(|| {
            evaluate_f64(
                black_box("det(inv([4, 7, 2; 2, 6, 1; 1, 3, 5]))"),
                &mut env,
                AngleMode::Rad,
            )
            .expect("mat")
        });
    });

    c.bench_function("eval_calculus_adaptive_simpson", |b| {
        let mut env = Environment::new();
        b.iter(|| {
            evaluate_f64(
                black_box("integrate(sin(x), x, 0, pi)"),
                &mut env,
                AngleMode::Rad,
            )
            .expect("integrate")
        });
    });
}

criterion_group!(benches, bench_frontend, bench_standard_and_advanced_eval);
criterion_main!(benches);
