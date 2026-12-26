# Mathematical Theory, Algorithms & Formal Reference

> **Purpose:** This document is the formal mathematical justification and technical reference for every symbolic, algebraic, topological, and numerical method implemented in P4 (v9.0.0+ pure-Rust/WebAssembly engine and interactive frontend). It states the governing theorems, exact coordinate formulas, sign and tolerance conventions, soundness guarantees and limitations, source-file correspondences, and primary literature citations.

---

## Table of Contents

1. [Problem Statement & Algebraic Preprocessing](#1-problem-statement--algebraic-preprocessing)
2. [Polynomial Root Isolation & Bivariate System Solving](#2-polynomial-root-isolation--bivariate-system-solving)
3. [Poincaré Compactification (p = q = 1)](#3-poincaré-compactification-p--q--1)
4. [Poincaré–Lyapunov (p, q) Compactification](#4-poincarélyapunov-p-q-compactification)
5. [Local Singularity Classification](#5-local-singularity-classification)
6. [Invariant & Center Manifolds + Tangency Validation](#6-invariant--center-manifolds--tangency-validation)
7. [Weak Focus, Center Problem & Poincaré–Lyapunov Constants](#7-weak-focus-center-problem--poincarélyapunov-constants)
8. [Quasi-Homogeneous Directional Blow-Up & Bendixson–Poincaré Index](#8-quasi-homogeneous-directional-blow-up--bendixsonpoincaré-index)
9. [Global Topological Verification: Poincaré–Hopf Index Sum](#9-global-topological-verification-poincaréhopf-index-sum)
10. [Numerical Integration & Implicit Curve Tracing](#10-numerical-integration--implicit-curve-tracing)
11. [Piecewise-Smooth (P5) & Filippov Systems](#11-piecewise-smooth-p5--filippov-systems)
12. [Limit Cycles, Compactified Transverse Sections, Return Map & Period](#12-limit-cycles-compactified-transverse-sections-return-map--period)
13. [Direction Field Pushforward, Evenly-Spaced Streamlines & Saddle Connection Detection](#13-direction-field-pushforward-evenly-spaced-streamlines--saddle-connection-detection)
14. [Parametric Families & Interactive Bifurcation Exploration](#14-parametric-families--interactive-bifurcation-exploration)
15. [Bibliography & Primary References](#15-bibliography--primary-references)

---

## 1. Problem Statement & Algebraic Preprocessing

P4 computes the qualitative global phase portrait of autonomous real planar polynomial differential systems:

```math
\dot{x} = P(x, y), \qquad \dot{y} = Q(x, y), \qquad P, Q \in \mathbb{R}[x, y].
```

In its **P5 / Filippov** extension, the plane is partitioned by finitely many algebraic separating curves (switching manifolds)

```math
\Sigma_k = \{(x, y) \in \mathbb{R}^2 : h_k(x, y) = 0\}, \qquad h_k \in \mathbb{R}[x, y], \quad k = 1, \dots, M,
```

assigning a polynomial vector field $f_i = (P_i, Q_i)$ to each open region characterized by a sign vector $s \in \lbrace -1, +1\rbrace^M$, where $s_k = \mathrm{sgn}\thinspace h_k(x, y)$.

### 1.1 Common Factor (GCF) Reduction & Square-Free Factorization
**Implementation:** `crates/p4-poly/src/gcd.rs`

If $G = \gcd(P, Q)$ has positive total degree $\deg(G) > 0$, then the real algebraic curve $\lbrace G(x, y) = 0\rbrace$ consists of non-isolated singular points. Writing

```math
P = G\,\tilde{P}, \qquad Q = G\,\tilde{Q},
```

the **reduced** vector field $(\tilde{P}, \tilde{Q})$ shares the same unoriented orbits as $(P, Q)$ on $\mathbb{R}^2 \setminus \lbrace G = 0\rbrace$: it preserves time direction wherever $G(x, y) > 0$ and reverses time direction wherever $G(x, y) < 0$. P4 studies $(\tilde{P}, \tilde{Q})$ algebraically and records $G$ so trajectories can be integrated with either the reduced flow or the original flow (multiplying the chart evaluation by $G$).

- **Exact rational GCD:** Over $\mathbb{Q}[x, y]$, denominators are cleared via $l = \mathrm{lcm}(\mathrm{denom}(P), \mathrm{denom}(Q))$, and $G = \gcd(lP, lQ)/l$ is computed in $\mathbb{Q}[x][y]$ using primitive pseudo-remainder sequences (with explicit cap `MAX_PRS_STEPS = 2048`). When a user supplies an explicit factor $g$, `study_vector_field_rbig` verifies exact divisibility $g \mid P$ and $g \mid Q$ before reducing.
- **Yun's square-free factorization:** Both univariate (`square_free_poly1_rbig`) and bivariate (`square_free_poly2_rbig`) polynomials are decomposed into pairwise coprime square-free factors $f = c \prod_m f_m^m$ using Yun's algorithm [Yun 1976]. This guarantees exact root-multiplicity inspection for Sturm isolation, Bendixson–Dulac sign certification, and implicit curve tracing (ensuring even-multiplicity factors such as $(x - y)^2$ retain a sign change across their zero locus).
- **Fused paired Horner evaluation (`CompiledVf2`):** For numerical ODE integration (`crates/p4-poly/src/fast_eval.rs`), $(P, Q)$ are stored as a dense row-major table of `[c_p, c_q]` pairs (falling back to sparse `Poly2` when `(deg_x + 1)(deg_y + 1) > 256`) and evaluated simultaneously via a single nested 2D Horner pass using IEEE-754 fused multiply–add (`f64::mul_add`). This preserves exact polynomial semantics (within $\le 10^{-13}(1 + |P|)$ rounding) while eliminating branching and enabling auto-vectorized NEON/AVX2 FMA execution.

### 1.2 Exact Hamiltonian Detection & Potential Construction
**Implementation:** `crates/p4-poly/src/poly2.rs`, `crates/p4-analysis/src/study.rs`

By **Poincaré's lemma** on the simply connected domain $\mathbb{R}^2$, the polynomial 1-form $\omega = P\thinspace dy - Q\thinspace dx$ is exact if and only if it is closed, i.e., the divergence vanishes identically:

```math
\mathrm{div}(P, Q) = \frac{\partial P}{\partial x} + \frac{\partial Q}{\partial y} \equiv 0.
```

In that case there exists a unique polynomial Hamiltonian $H \in \mathbb{R}[x, y]$ (up to an additive constant, fixed by $H(0, 0) = 0$) satisfying Hamilton's equations $P = \partial_y H$ and $Q = -\partial_x H$, constructed explicitly in `Poly2::hamiltonian` by:

```math
H(x, y) = \int_0^y P(x, \eta)\,d\eta - \int_0^x Q(\xi, 0)\,d\xi.
```

*Verification:* Differentiating with respect to $y$ yields $\partial_y H(x, y) = P(x, y)$ directly. Differentiating with respect to $x$ and substituting $\partial_x P = -\partial_y Q$ yields:

```math
\frac{\partial H}{\partial x}(x, y) = \int_0^y \left(-\frac{\partial Q}{\partial \eta}(x, \eta)\right) d\eta - Q(x, 0) = -\big(Q(x, y) - Q(x, 0)\big) - Q(x, 0) = -Q(x, y).
```

- **Exact vs. numeric modes:** Over `RBig`, `Poly2::is_hamiltonian` and `Poly2::hamiltonian` are exact algebraic identities with zero rounding error. Over `MpFloat`, `study_vector_field_mpf` drops divergence terms with magnitude $\le \max(\text{tol}, 10^{-12})$ before testing for identically zero divergence and constructing $H$ in `f64`.
- **Center consequence:** Because $H$ is a non-constant real-analytic first integral whose level curves surround any non-degenerate local extremum, every isolated singularity of a Hamiltonian system with purely imaginary eigenvalues ($\Delta > 0, \rho = 0$) is guaranteed to be a true **center** without invoking Lyapunov-constant recursion (§7).

### 1.3 Bendixson–Dulac Non-Existence Criterion
**Implementation:** `crates/p4-analysis/src/diagnostics.rs`

**Theorem (Bendixson 1901; Dulac 1937).** Let $D \subseteq \mathbb{R}^2$ be a simply connected open region and $B \in C^1(D, \mathbb{R})$ a Dulac multiplier. If $\mathrm{div}(B P, B Q) = \partial_x(BP) + \partial_y(BQ)$ does not change sign on $D$ and is not identically zero on any open subset of $D$, then the system $(\dot{x}, \dot{y}) = (P, Q)$ admits no simple closed orbit (and hence no limit cycle or graphic formed by orbits) contained in $D$.

*Proof sketch:* If $\gamma = \partial \Omega$ were a simple closed orbit bounding $\Omega \subseteq D$, Green's theorem would give

```math
\iint_\Omega \mathrm{div}(BP, BQ)\,dx\,dy = \oint_\gamma B\,(P\,dy - Q\,dx) = \int_0^T B\,(P\dot{y} - Q\dot{x})\,dt = 0,
```

contradicting a non-vanishing constant-sign integrand. P4 currently applies this theorem with the constant multiplier $B \equiv 1$ on $D = \mathbb{R}^2$.

#### Sound Decision Hierarchy (`analyze_bendixson_dulac_rbig`)
Let $D(x, y) = \partial_x P + \partial_y Q \in \mathbb{Q}[x, y]$ with total degree $d$. P4 uses a **zero-false-positive** hierarchy: `no_limit_cycles = true` is reported *only* when global constant sign is mathematically certified.

1. **$D \equiv 0$:** Classified `Zero` (area-preserving; inconclusive).
2. **Constant $d = 0$, $D = c \neq 0$:** Certified `Positive` ($c > 0$) or `Negative` ($c < 0$); `no_limit_cycles = true`.
3. **Odd total degree $d$:** Always changes sign along lines at infinity, hence classified `Indefinite`.
4. **Uniform-sign even-exponent monomials:** If every term $c_{ij} x^i y^j$ has both $i$ and $j$ even and all $c_{ij}$ share the same strict sign, then $D$ is globally definite (`Positive`/`Negative` if $c_{00} \neq 0$) or semidefinite (`NonNegative`/`NonPositive` if $c_{00} = 0$); `no_limit_cycles = true`.
5. **Even-degree univariate $D(x)$ or $D(y)$:** Apply Yun's square-free factorization $D = c \prod_m f_m^m$ and exact Sturm root isolation (`isolate_real_roots_rbig`, §2.1) to each factor $f_m$:
   - If any factor has a real root with odd multiplicity $m$, $D$ crosses zero $\implies$ `Indefinite`.
   - If all real roots have even multiplicity $m$, $D$ touches zero without changing sign $\implies$ `NonNegative` (leading coeff $> 0$) or `NonPositive` ($< 0$); `no_limit_cycles = true`.
   - If no real roots exist $\implies$ `Positive` or `Negative`; `no_limit_cycles = true`.
6. **General bivariate quadratic $D(x, y) = ax^2 + bxy + cy^2 + dx + ey + f$:** Compute the exact discriminant $\Delta = 4ac - b^2$:
   - **$\Delta > 0$ (elliptic paraboloid):** Strictly definite quadratic part with unique stationary point
     $$(x^\ast, y^\ast) = \left(\frac{be - 2cd}{\Delta},\enspace  \frac{bd - 2ae}{\Delta}\right).$$
     If $a > 0$: $D(x^\ast, y^\ast) > 0 \implies$ `Positive`, $= 0 \implies$ `NonNegative`, $< 0 \implies$ `Indefinite` (reversed for $a < 0$).
   - **$\Delta < 0$ (hyperbolic saddle):** Classified `Indefinite`.
   - **$\Delta = 0$ (parabolic cylinder, $b^2 = 4ac$):** If $a \neq 0$, substitute $u = x + \frac{b}{2a}y$ to obtain
     $$D = au^2 + du + \left(e - \frac{bd}{2a}\right)y + f.$$
     If $e - \frac{bd}{2a} \neq 0$, the linear $y$-term makes $D$ unbounded above and below (`Indefinite`). Otherwise classify from $\delta_u = d^2 - 4af$: $\delta_u < 0 \implies$ strict sign of $a$; $\delta_u = 0 \implies$ semidefinite sign of $a$; $\delta_u > 0 \implies$ `Indefinite`. The symmetric case $a = b = 0, c \neq 0$ is classified identically in $y$ via $d$ and $\delta_y = e^2 - 4cf$.
7. **Higher even-degree multivariate $D(x, y)$ ($d \ge 4$):** Evaluate $D$ on the finite Cartesian grid $\lbrace -5, -2.5, -1, -0.5, 0, 0.5, 1, 2.5, 5\rbrace^2$ and two rings of 16 angles at $r \in \lbrace 20, 100\rbrace$. Opposite signs witness `Indefinite`. Otherwise P4 conservatively returns `Unknown` (`no_limit_cycles = false`), because certifying global non-negativity of general even-degree multivariate polynomials requires Cylindrical Algebraic Decomposition [Collins 1975] or Sum-of-Squares semidefinite relaxations [Parrilo 2003].

- **Numeric mode (`analyze_bendixson_dulac_f64`):** Uses the same conservative structure with tolerance-filtered coefficients ($|c| > \text{tol}$) and Aberth–Ehrlich univariate root checks (§2.2).

---

## 2. Polynomial Root Isolation & Bivariate System Solving

### 2.1 Exact Univariate Real Root Isolation
**Implementation:** `crates/p4-roots/src/univariate.rs`

For a square-free polynomial $f \in \mathbb{Q}[x]$ of degree $d \ge 1$ (obtained via Yun's decomposition [Yun 1976]):

1. **Cauchy root bound [Cauchy 1829]:** Every root $z \in \mathbb{C}$ satisfies $|z| \le B$, where
   $$B = 1 + \max_{0 \le i < d} \left|\frac{a_i}{a_d}\right|.$$
2. **Sturm sequence & theorem [Sturm 1829]:** Construct the signed remainder chain $p_0 = \mathrm{monic}(f)$, $p_1 = \mathrm{monic}(f')$, $p_{k+1} = -\mathrm{rem}(p_{k-1}, p_k)$ until a constant is reached (capped at `MAX_STURM_STEPS = 512`). For any non-root endpoints $a < b$, the number of distinct real roots of $f$ in $(a, b)$ equals $V(a) - V(b)$, where $V(x)$ counts sign variations in $(p_0(x), p_1(x), \dots)$ after discarding zeros.
3. **Isolation & refinement:** Binary subdivision of $[-B, B]$ isolates every root into a disjoint rational bracket $[lo, hi]$ containing exactly one simple root (capped at `MAX_BISECT_ITERS = 10_000`). Each irrational bracket is refined in arbitrary-precision `MpFloat` via safeguarded Newton–bisection (`MAX_REFINE_ITERS = 512`).
4. **Exact rational certification:** Continued-fraction convergents $p_n/q_n$ with $q_n \le 10^6$ are tested by *exact* rational substitution $f(p_n/q_n) = 0$ over `RBig`; a root is tagged `RealRoot::Exact` only when the residual vanishes identically.

### 2.2 Numeric Univariate Root-Finding (Aberth–Ehrlich)
**Implementation:** `crates/p4-roots/src/numeric.rs`

In both `f64` and arbitrary-precision `MpFloat`, P4 finds all complex roots simultaneously via the cubically convergent **Aberth–Ehrlich iteration** [Ehrlich 1967; Aberth 1973] (capped at `MAX_ABERTH_ITERS = 500`):

```math
z_i^{(k+1)} = z_i^{(k)} - \frac{w_i^{(k)}}{1 - w_i^{(k)} \sum_{j \neq i} \frac{1}{z_i^{(k)} - z_j^{(k)}}}, \qquad w_i^{(k)} = \frac{f(z_i^{(k)})}{f'(z_i^{(k)})}.
```

Roots are initialized on an asymmetric circle of Cauchy radius $z_k^{(0)} = B\thinspace e^{i(2\pi k/d + \phi_0)}$ ($\phi_0 = 0.1234567$) to break symmetry on real/even polynomials. Candidates with $|\mathrm{Im}\thinspace z_i| \le \text{tol}_{\text{im}}$ are retained as real roots, deduplicated, and polished with bounded Newton iterations (`MAX_NEWTON_POLISH = 64`).

### 2.3 Bivariate Polynomial Systems (Resultant, Exact RUR & Krawczyk Subdivision)
**Implementation:** `crates/p4-roots/src/bivariate.rs`, `crates/p4-roots/src/rur.rs`, `crates/p4-roots/src/interval.rs`
**References:** [Collins 1971; Della Dora–Dicrescenzo–Duval 1985; Rouillier 1999; Moore 1966; Krawczyk 1969; Cox–Little–O'Shea 2015]

To isolate all real solutions of $P(x, y) = Q(x, y) = 0$:

1. **Exact Rational Univariate Representation (`rur.rs`):** For coprime systems over $\mathbb{Q}$ (`degree_x >= 1 && degree_y >= 1`), P4 applies a generic linear shear $x = u + \lambda y$ ($\lambda \in \lbrace 0, 1, -1, 2, -2, 3, -3, 5, -5\rbrace$), computes the square-free factors of the Sylvester resultant $R_\lambda(u) = \mathrm{Res}_y(P_\lambda, Q_\lambda) \in \mathbb{Q}[u]$ [Collins 1971], and runs the Euclidean GCD in $y$ over the quotient ring $\mathbb{Q}[u]/(f(u))$ using **D5 dynamic factor splitting** [Della Dora–Dicrescenzo–Duval 1985] whenever $\gcd(\mathrm{lc}_y(b), f(u))$ is non-trivial. Each separated component (`deg_y == 1`, $A(u)y + B(u)$ with $A$ invertible mod $f_k$) yields an exact rational parameterization [Rouillier 1999]:

```math
f_k(u) = 0, \qquad y(u) \equiv -B(u)\,A(u)^{-1} \pmod{f_k(u)}, \qquad x(u) \equiv u + \lambda\,y(u) \pmod{f_k(u)}.
```

Rational roots of $f_k$ yield exact `RealPoint::Exact` coordinates directly; irrational roots are evaluated in `MpFloat`, polished with damped 2D Newton (`MAX_NEWTON_2D_ITERS = 64`), and checked for continued-fraction rationality.
2. **Resultant back-substitution fallback (`bivariate.rs`):** If no candidate shear produces a clean degree-1 separation across all fibers, P4 falls back to Sturm root isolation of $R_\lambda(u)$ (§2.1), univariate Aberth–Ehrlich substitution in $y$ (§2.2), and damped 2D Newton polishing.
3. **Certified Interval Newton / Krawczyk subdivision (`interval.rs`):** For high-degree numeric systems ($\deg P \cdot \deg Q > 16$, or whenever exact resultant elimination fails) and bounded-domain queries (`solve_bivariate_mpf_in_box`), P4 uses outward-rounded IEEE-754 interval arithmetic [Moore 1966] (via MSRV-safe bit-level `next_down_f64` / `next_up_f64`) and the 2D **Krawczyk operator** [Krawczyk 1969] on a box $X = X_1 \times X_2$ with midpoint $m = \mathrm{mid}(X)$ and preconditioner $Y \approx J(m)^{-1}$:

```math
K(X) = m - Y F(m) + \big(I - Y J(X)\big)(X - m).
```

By Banach's fixed-point theorem:
- $K(X) \cap X = \emptyset \implies$ **zero** roots exist in $X$ (pruned immediately).
- $K(X) \subsetneq \mathrm{int}(X) \implies$ a **unique simple root** exists in $X$ (`certified_unique = true`); the box is contracted via iterated Krawczyk intersections $X \leftarrow X \cap K(X)$ down to `tol` and optionally refined in `MpFloat`.
- Otherwise, the box is bisected along its widest dimension, subject to explicit `max_boxes` and `max_depth` caps.

*Scope note:* Interval Newton guarantees uniqueness and completeness strictly within the configured finite search box $[x_{\min}, x_{\max}] \times [y_{\min}, y_{\max}]$; multiple (singular) roots where $J$ is non-invertible fall back to bisection down to `tol` with `certified_unique = false`.

---

## 3. Poincaré Compactification ($p = q = 1$)

**Implementation:** `crates/p4-poly/src/charts.rs`, `crates/p4-ode/src/charts.rs`
**References:** [Poincaré 1881; Dumortier–Llibre–Artés 2006, Ch. 5]

To analyze dynamics as $x^2 + y^2 \to \infty$, $\mathbb{R}^2$ is identified with the tangent plane $Z = 1$ to the unit **Poincaré sphere** $S^2 = \lbrace (X, Y, Z) \in \mathbb{R}^3 : X^2 + Y^2 + Z^2 = 1\rbrace$. Central projection from the origin maps $\mathbb{R}^2$ diffeomorphically onto the open upper hemisphere $S^2_+ = \lbrace Z > 0\rbrace$ (and antipodally onto $S^2_- = \lbrace Z < 0\rbrace$). The **equator at infinity** is the invariant circle $S^1_\infty = \lbrace Z = 0\rbrace$.

### 3.1 Sphere ↔ Plane Maps

```math
(X, Y, Z) = \frac{(x, y, 1)}{\sqrt{1 + x^2 + y^2}}, \qquad (x, y) = \left(\frac{X}{Z}, \frac{Y}{Z}\right).
```

### 3.2 Local Tangent Charts & Desingularized Vector Fields
Let $d = \max(\deg P, \deg Q)$. After multiplying the induced vector field on $S^2$ by $Z^{d-1}$ to remove poles along $Z = 0$, the flow extends analytically across $S^1_\infty$ in the four local tangent-plane charts ($X = \pm 1$, $Y = \pm 1$):

| Chart | Hemisphere | Substitution $(x, y)$ | Chart Coords $(z_1, z_2)$ | Desingularized ODE $(\dot{z}_1, \dot{z}_2)$ |
|---|---|---|---|---|
| $U_1$ | $X > 0$ | $(1/z_2,\thinspace  z_1/z_2)$ | $(Y/X,\thinspace  Z/X)$ | $\big(z_2^d(-z_1 P + Q),\enspace  -z_2^{d+1} P\big)$ |
| $V_1$ | $X < 0$ | $(-1/z_2,\thinspace  z_1/z_2)$ | $(-Y/X,\thinspace  -Z/X)$ | $\big(z_2^d(z_1 P + Q),\enspace  z_2^{d+1} P\big)$ |
| $U_2$ | $Y > 0$ | $(z_1/z_2,\thinspace  1/z_2)$ | $(X/Y,\thinspace  Z/Y)$ | $\big(z_2^d(P - z_1 Q),\enspace  -z_2^{d+1} Q\big)$ |
| $V_2$ | $Y < 0$ | $(z_1/z_2,\thinspace  -1/z_2)$ | $(-X/Y,\thinspace  -Z/Y)$ | $\big(z_2^d(P + z_1 Q),\enspace  z_2^{d+1} Q\big)$ |

- **Antipodal symmetry:** For $(p, q) = (1, 1)$, the flow on $V_i$ equals $(-1)^{d-1}$ times the antipodal image of the flow on $U_i$ (`dir_vec_field` $= (-1)^{d-1}$: $+1$ when $d - 1$ is even, $-1$ when $d - 1$ is odd). Note that this time reversal (when $d$ is even) preserves every singularity's Poincaré–Hopf index (§9).
- **Line of singularities at infinity (`sing_inf`):** Occurs when $f_{U_1}|_{z_2=0} \equiv (0, 0)$, equivalently when the homogeneous degree $d$ parts satisfy $x Q_d(x, y) - y P_d(x, y) \equiv 0$. All four charts are divided by an extra factor of $z_2$ (removing one power from the time rescaling, §12.3), and `sing_inf = true` is recorded.
- **Formatted chart expressions:** Both Poincaré and Poincaré–Lyapunov studies emit the transformed chart equations ($U_1, V_1, U_2, V_2$ in $(z_1, z_2)$ coordinates) into `inf_log`, rendered in the web/desktop **Infinite Log** tab via KaTeX.

### 3.3 Display Disc Projection & Chart-Switching Rule
The upper hemisphere $`S^2_+`$ is projected onto the closed unit disc $`\overline{\mathbb{D}} = \{(u, v) : u^2 + v^2 \le 1\}`$ via central projection from $`(0, 0, \mathcal{P})`$ with $`\mathcal{P} \le 0`$ (default $`\mathcal{P} = -1`$, **stereographic**; $`\mathcal{P} = 0`$, **orthographic** $`(u, v) = (X, Y)`$):

```math
(u, v) = \frac{-\mathcal{P}}{Z - \mathcal{P}}(X, Y), \qquad k = \frac{\sqrt{\mathcal{P}^2(1 - r^2) + r^2} - r^2}{\mathcal{P}^2 + r^2}, \qquad (X, Y, Z) = \big((1 + k)u,\, (1 + k)v,\, -k\mathcal{P}\big),
```

where $r^2 = u^2 + v^2 \le 1$.

To keep chart coordinates bounded during integration (`select_poincare_chart`, threshold `ZCOORD` $= \frac{\sqrt{2}}{2}$):
- If $|Z| \ge \frac{\sqrt{2}}{2}$ (i.e., $x^2 + y^2 \le 1$): use finite chart $R^2$.
- Else if $|X| \ge |Y|$: use $U_1$ ($X \ge 0$) or $V_1$ ($X < 0$).
- Else: use $U_2$ ($Y \ge 0$) or $V_2$ ($Y < 0$).

---

## 4. Poincaré–Lyapunov $(p, q)$ Compactification

**Implementation:** `crates/p4-poly/src/charts.rs`, `crates/p4-ode/src/charts.rs`
**References:** [Brunella–Miari 1990; Dumortier–Llibre–Artés 2006, Ch. 5]

For systems with unequal dominant balance in $x$ and $y$ (e.g., Liénard and Van der Pol equations), assign positive integer weights $(p, q) \neq (1, 1)$. The **$(p, q)$-quasi-homogeneous degree** of a monomial is $\deg_{p,q}(x^i y^j) = pi + qj$, and the quasi-homogeneous degree of the vector field is

```math
c = \max\!\big(\deg_{p,q}(P) - p,\; \deg_{p,q}(Q) - q\big).
```

### 4.1 Domain Split (`SpherePoint`)
The compactification splits into two smoothly joined domains encoded at compile time via `SpherePoint`:
- **Finite unit disc** ($x^2 + y^2 \le 1$): `SpherePoint::PlFinite([x, y])`.
- **Infinity cylinder** ($x^2 + y^2 > 1$): `SpherePoint::PlCylinder { r, theta }` with $r \in [0, 1)$, related to $(x, y)$ by weighted polar coordinates:
  $$x = \frac{\cos\theta}{r^p}, \qquad y = \frac{\sin\theta}{r^q}.$$
  The inverse map solves the strictly increasing polynomial equation
  $$x^2 r^{2p} + y^2 r^{2q} - 1 = 0, \qquad r \in (0, 1],$$
  via safeguarded Newton–bisection (`solve_pl_radius`, up to 64 iterations), then sets $\theta = \mathrm{atan2}(r^q y,\thinspace  r^p x)$.

### 4.2 Directional Charts & Cylindrical ODE
After multiplying the vector field by the positive factor $z_2^c$ (or $r^c(p\cos^2\theta + q\sin^2\theta)$ on the cylinder):

- **$U_1$ ($+$) and $V_1$ ($-$):** $x = \pm z_2^{-p}$, $y = z_1 z_2^{-q}$,
  $$\dot{z}_1 = z_2^{c+q} Q \mp \frac{q}{p}\thinspace z_1 z_2^{c+p} P, \qquad \dot{z}_2 = \mp \frac{1}{p}\thinspace z_2^{c+p+1} P.$$
- **$U_2$ ($+$) and $V_2$ ($-$):** $x = z_1 z_2^{-p}$, $y = \pm z_2^{-q}$,
  $$\dot{z}_1 = z_2^{c+p} P \mp \frac{p}{q}\thinspace z_1 z_2^{c+q} Q, \qquad \dot{z}_2 = \mp \frac{1}{q}\thinspace z_2^{c+q+1} Q.$$
- **Cylinder chart $(r, \theta)$:**
  $$\dot{r} = r^c\big(-r^{p+1}\cos\theta\thinspace P - r^{q+1}\sin\theta\thinspace Q\big), \qquad \dot{\theta} = r^c\big(-q r^p \sin\theta\thinspace P + p r^q \cos\theta\thinspace Q\big).$$

*Loss of antipodal symmetry:* Unlike $(p, q) = (1, 1)$, weights $(p, q) \neq (1, 1)$ break antipodal symmetry (and even $p$ or $q$ restricts charts to $z_2 \ge 0$). Therefore all four charts $U_1, V_1, U_2, V_2$ are solved, logged into `inf_log`, and classified independently.

### 4.3 Display Annulus Projection
With inner disc radius `PL_ANNULUS_RADIUS` ($R_0 = 0.25$), `plsphere_to_annulus` and `annulus_to_plsphere` implement a piecewise-linear radial map onto the unit disc:
- Finite `PlFinite([x, y])` $\mapsto (R_0 x,\thinspace  R_0 y)$ on $\sqrt{u^2 + v^2} \le R_0$.
- Cylinder `PlCylinder { r, theta }` $\mapsto \big(1 - (1 - R_0) r\big)(\cos\theta, \sin\theta)$ on the outer annulus $R_0 \le \sqrt{u^2 + v^2} \le 1$, with inverse
  $$r = \frac{1 - \sqrt{u^2 + v^2}}{1 - R_0}, \qquad \theta = \mathrm{atan2}(v, u).$$

---

## 5. Local Singularity Classification

**Implementation:** `crates/p4-analysis/src/classify.rs`, `crates/p4-analysis/src/infinity.rs`
**References:** [Grobman 1959; Hartman 1960; Andronov et al. 1973; Dumortier–Llibre–Artés 2006, Ch. 2]

At an isolated singularity $(x_0, y_0)$, let the Jacobian matrix be

```math
J = \begin{pmatrix} P_x & P_y \\ Q_x & Q_y \end{pmatrix}_{(x_0, y_0)} = \begin{pmatrix} a & b \\ c & d \end{pmatrix},
```

with determinant $\Delta = ad - bc$, trace $\rho = a + d$, and discriminant $\sigma = \rho^2 - 4\Delta$. By the **Hartman–Grobman theorem**, hyperbolic singularities ($\mathrm{Re}\thinspace \lambda_i \neq 0$) are locally topologically equivalent to their linearizations:

| Condition | Class | Subclassification / Action |
|---|---|---|
| $\Delta < 0$ | **Hyperbolic Saddle** | Diagonalize with eigenvectors, scale $\max\lvert c_{ij}\rvert = 1000$, compute invariant-manifold Taylor jets (§6) |
| $\Delta > 0,\enspace  \sigma \ge 0$ | **Node** | Stable ($\rho < 0$) or unstable ($\rho > 0$); records eigenvalue ratio |
| $\Delta > 0,\enspace  \sigma < 0,\enspace  \rho \neq 0$ | **Strong Focus** | Stable ($\rho < 0$) or unstable ($\rho > 0$) |
| $\Delta > 0,\enspace  \sigma < 0,\enspace  \rho = 0$ | **Weak Focus / Center** | Hamiltonian shortcut (§1.2) or Poincaré–Lyapunov focal values (§7) |
| $\Delta = 0,\enspace  \rho \neq 0$ | **Semi-Elementary** | Center manifold reduction $y = h(x) \implies \dot{x} = a_m x^m + \cdots$; classify `stype1 ∈ 1..8` below |
| $\Delta = 0,\enspace  \rho = 0$ | **Non-Elementary (Degenerate)** | Quasi-homogeneous directional blow-up desingularization (§8) |

### 5.1 Semi-Elementary Classification (Andronov–Leontovich Theorem)
After diagonalizing so the $x$-axis is the center direction ($\lambda_1 = 0$) and the $y$-axis is hyperbolic ($\lambda_2 = \rho \neq 0$), restrict to the center manifold $y = h(x)$ (§6) to obtain the leading nonzero term $\dot{x}|_{y=h(x)} = a_m x^m + O(x^{m+1})$ with $m \ge 2$. By Theorem 2.19 of [Dumortier–Llibre–Artés 2006] (originating in [Andronov et al. 1973]):

| Parity of $m$ | Sign of $a_m$ | Sign of $\lambda_2$ | `stype1` | Topological Type | Index |
|---|---|---|---|---|---|
| even | $a_m \ge 0$ | $\lambda_2 > 0$ / $\lambda_2 < 0$ | `1` / `2` | Saddle-node | $0$ |
| even | $a_m < 0$ | $\lambda_2 > 0$ / $\lambda_2 < 0$ | `3` / `4` | Saddle-node | $0$ |
| odd | $a_m \ge 0$ | $\lambda_2 > 0$ | `5` | Unstable node | $+1$ |
| odd | $a_m \ge 0$ | $\lambda_2 < 0$ | `6` | Saddle (unstable center) | $-1$ |
| odd | $a_m < 0$ | $\lambda_2 > 0$ | `7` | Saddle (stable center) | $-1$ |
| odd | $a_m < 0$ | $\lambda_2 < 0$ | `8` | Stable node | $+1$ |

### 5.2 Singularities at Infinity
When `sing_inf = false`, the equator $z_2 = 0$ is invariant, so the Jacobian at any infinite singularity $(x_0, 0)$ is upper-triangular:

```math
J = \begin{pmatrix} L_1 & b \\ 0 & L_2 \end{pmatrix}.
```

Its eigenvalues $L_1, L_2$ are read off directly from the diagonal without solving a quadratic. The equator itself is always an invariant manifold.

---

## 6. Invariant & Center Manifolds + Tangency Validation

**Implementation:** `crates/p4-analysis/src/classify.rs`, `crates/p4-analysis/src/separatrice.rs`
**References:** [Carr 1981; Dumortier–Llibre–Artés 2006, Ch. 2]

- **Coefficient scaling (`normalize_1000`):** Before jet computation, diagonalized local systems are scaled so $\max|c_{ij}| = 1000$ (reverting if scaling would annihilate both linear terms).
- **Eigenvector conditioning (`eigenvector_2x2`):** When constructing the diagonalizing basis from a shifted Jacobian row, P4 selects the row with the larger Euclidean norm and forms its orthogonal unit vector directly, avoiding division by a near-zero entry.
- **Hyperbolic invariant manifolds (saddles):** Given diagonalized $\dot{x} = L_1 x + \tilde{P}(x, y)$, $\dot{y} = L_2 y + \tilde{Q}(x, y)$ with $L_1 L_2 < 0$, iteratively eliminate $[x^k]\dot{y}(x, 0)$ via near-identity transformations $y = \bar{y} + \lambda_k x^k$:
  $$\lambda_k = \frac{[x^k]\mathrm{vf}_2(x, 0)}{L_1 k - L_2}, \qquad \bar{y}' = \mathrm{vf}_2(x, \bar{y} + \lambda_k x^k) - \lambda_k k x^{k-1} \bar{x}'.$$
- **Center manifolds (semi-elementary):** Same recurrence with $L_1 = 0$, giving $`\lambda_k = -[x^k]\mathrm{vf}_2(x, 0)/L_2`$, automatically increasing degree until $\dot{x}|_{y=h(x)} \not\equiv 0$ (or `taylor_level` / `max_level` is reached). After stripping degree $< 2$ dust from $\mathrm{vf}_1$ (and $(0, 0)$ / $(1, 0)$ dust from $\mathrm{vf}_2$), each substitution $y \mapsto y + \lambda_k x^k$ ($k \ge 2$) modifies only degrees $\ge k + 1$ in $\mathrm{vf}_1(x, 0)$. Accordingly, P4 checks degree $2$ before step $k = 2$ and degree $k + 1$ immediately after step $k$, recording the first nonzero leading term $(m, a_m)$ against a **per-degree dust threshold** anchored to the initial vector-field scale, `StudyConfig::precision`, and the accumulated substitution scale at degree $m$ (preventing rapid high-order growth of $\lambda_k$ in stiff systems from masking a genuine low-degree leading term).
- **Angular tangency validation (`separatrice.rs`):** When `test_sep` is enabled, a candidate Taylor polynomial $y = S(x)$ is tested out to radius $R = 1.5\varepsilon$ at 100 samples $t_i = \frac{i+1}{100}t^\ast$. Comparing the vector-field direction $\theta_{\text{vec},i} = \mathrm{atan2}(Q, P)$ against the oriented curve tangent $\theta_{\text{sep},i} = \mathrm{atan2}(S'(t_i), 1) + c$ ($c = \pi$ when flow moves toward $-x$, else $0$), the jet is accepted iff the shortest circular difference satisfies $\Delta\theta_i \le 10^{-6}$ rad for all $i$.

---

## 7. Weak Focus, Center Problem & Poincaré–Lyapunov Constants

**Implementation:** `crates/p4-analysis/src/lyapunov.rs`
**References:** [Poincaré 1885; Lyapunov 1892; Bautin 1952; Sibirskii 1965; Dumortier–Llibre–Artés 2006, Ch. 4]

### 7.1 Canonical Complexification & Time-Reversal Sign Convention
Translate $(x_0, y_0) \to (0, 0)$. For a linear part $(a_{10}x + a_{01}y,\enspace  b_{10}x - a_{10}y)$ with $-a_{01}b_{10} - a_{10}^2 > 0$, let $s = \sqrt{-a_{01}b_{10} - a_{10}^2}$ and apply:

```math
\bar{x} = \frac{-b_{10}x + a_{10}y}{s}, \qquad \bar{y} = y, \qquad \tilde{t} = -s\,t.
```

This normalizes the linear part to $(-\bar{y}, \bar{x})$. Introducing $z = \bar{x} + i\bar{y}$, $\bar{z} = \bar{x} - i\bar{y}$ yields the canonical complex equation:

```math
\dot{z} = iz + F(z, \bar{z}), \qquad F(z, \bar{z}) = \sum_{m \ge 2} F_m(z, \bar{z}).
```

> **Sign convention (critical):** Because $\tilde{t} = -s\thinspace t$ reverses time, the sign of the first nonzero focal value $V_{\text{code}}(2k+1)$ is inverted relative to forward physical time: **`V < 0` $\implies$ unstable weak focus**; **`V > 0` $\implies$ stable weak focus**.

### 7.2 Formal Integrating Factor Recurrence ($O(k^2)$ DP)
Seek a real formal series $M(z, \bar{z}) = 1 + \sum_{n \ge 1} M_n(z, \bar{z})$ ($M_n = \overline{M_n}$, homogeneous of degree $n$) such that

```math
\mathrm{div}(M X) = 2\,\mathrm{Re}\!\left(\partial_z\big(M(iz + F)\big)\right) = \sum_{k \ge 1} V_{2k+1}(z\bar{z})^k.
```

Equating homogeneous degrees gives the recurrence implemented in `compute_lyapunov_constants`:

```math
M_0 = 1, \qquad M_n = -\sum_{j=0}^{n-1} \mathrm{Im}\!\Big(G\big(\partial_z(M_j F_{n+1-j})\big)\Big), \qquad G(c\,z^p\bar{z}^q) = \begin{cases} \dfrac{2}{p - q}\,c\,z^p\bar{z}^q & p \neq q, \\[6pt] 0 & p = q, \end{cases}
```

```math
V_{\text{code}}(2k+1) = \sum_{j=0}^{2k-1} \mathrm{Re}\!\left([z^k\bar{z}^k]\,\partial_z(M_j F_{2k+1-j})\right) = \frac{1}{2} V_{2k+1}.
```

The classical Poincaré return-map Lyapunov constant is $L_k = \frac{2\pi}{k+1} V_{\text{code}}(2k+1)$. Caching $M_1, \dots, M_{2k-1}$ in memory yields $O(k^2)$ polynomial operations over generic scalar `T` (`f64`, arbitrary-precision `dashu-float` `MpFloat`, or exact `dashu_ratio::RBig`), with resonant terms ($p = q$) consistently zeroed by $G$ across all backends.

### 7.3 Center-Problem Stopping Bounds
When all focal values up to the bound vanish (within tolerance):
- **Hamiltonian system (§1.2):** Proven center immediately (`CenterReason::Hamiltonian`).
- **Quadratic system ($\deg F = 2$):** By **Bautin's theorem** [Bautin 1952], the cyclicity of a weak focus is at most 3; $V_3 = V_5 = V_7 = 0$ implies a center (`CenterReason::QuadraticBautin`).
- **Linear + homogeneous cubic system:** By **Sibirskii's theorem** [Sibirskii 1965], $V_3 = V_5 = V_7 = V_9 = V_{11} = 0$ implies a center (`CenterReason::LinearPlusCubic`).
- **General degree:** Evaluates up to `weakness_level`; if all vanish, reports `WeakFocusKind::Undetermined`.

---

## 8. Quasi-Homogeneous Directional Blow-Up & Bendixson–Poincaré Index

**Implementation:** `crates/p4-analysis/src/blowup.rs`
**References:** [Seidenberg 1968; Dumortier 1977; Andrew 1979; Brunella–Miari 1990; Bendixson 1901; Dumortier–Llibre–Artés 2006, Ch. 3]

By **Seidenberg's / Dumortier's desingularization theorems**, every isolated analytic planar singularity with non-trivial finite jet admits a finite sequence of blow-ups yielding only elementary singularities. P4 implements Dumortier's quasi-homogeneous directional blow-up:

1. **Newton polygon:** Map each nonzero monomial $x^i y^j$ in $\dot{x}$ to $(i - 1, j)$ and in $\dot{y}$ to $(i, j - 1)$. Compute the lower-left convex hull of the Pareto-minimal support points via **Andrew's monotone chain** in $O(N \log N)$ time [Andrew 1979]. From the leading edge $\gamma_1$ with slope $\Delta y / \Delta x = -\alpha / \beta$, extract coprime positive integer weights $(\alpha, \beta)$ and quasi-homogeneous degree $d = \alpha p_x + \beta p_y$.
2. **Directional pullback:**
   - $x$-direction ($\text{dir} \in \lbrace +1, -1\rbrace$): $x = \text{dir} \cdot \bar{x}^\alpha$, $y = \bar{x}^\beta \bar{y}$, then divide the pulled-back vector field by $\bar{x}^d$.
   - $y$-direction: conjugate the $x$-direction pullback by swapping $(x, y) \leftrightarrow (y, x)$ and weights $(\beta, \alpha, d)$.
3. **Exceptional divisor analysis:** Along $\bar{x} = 0$, find real roots of the tangential characteristic polynomial $\mathrm{tg}(y) = 0$ (using square-free decomposition). At each root $(0, y_0)$, the radial and tangential eigenvalues are $L_1 = \mathrm{pg}(y_0)$ and $L_2 = \mathrm{tg}'(y_0)$:
   - $L_1 = L_2 = 0$: recurse (`blowing_up2`, bounded by `config.max_level`).
   - Elementary singularity (saddle, node, semi-elementary): compute local manifold and record `stype ∈ 1..12`.
   - **Dicritical (star-like) case ($\mathrm{tg} \equiv 0$):** Solve contact points $\mathrm{pg}(y) = 0$ and recurse with `star_like = true`, assigning `stype ∈ 13..16`.
4. **Blow-down chain:** Compose recorded steps backward:
   $$(x, y) \mapsto \big(x_0 + c_1 x^{d_1} y^{d_2},\enspace  y_0 + c_2 x^{d_3} y^{d_4}\big).$$
5. **Sector decomposition & Bendixson–Poincaré index:** Walk adjacent separatrices counterclockwise to classify each local sector as hyperbolic (`HYP`), elliptic (`ELL`), or parabolic (`PAR`). By the **Bendixson index formula** [Bendixson 1901], if the singularity has $e$ elliptic and $h$ hyperbolic sectors:
   $$\mathrm{ind}(p) = 1 + \frac{e - h}{2}.$$
   For infinite degenerate singularities, separatrices are split by the sign of $z_2$ across $U_i$ and antipodal $V_i$ charts.

---

## 9. Global Topological Verification: Poincaré–Hopf Index Sum

**Implementation:** `crates/p4-analysis/src/study.rs` (`PoincareHopfCheck`), `crates/p4-analysis/src/types.rs` (`Singularity::poincare_index`)
**References:** [Poincaré 1885; Hopf 1926; Milnor 1965, Ch. 6; Dumortier–Llibre–Artés 2006, Ch. 6]

**Theorem (Poincaré–Hopf).** Let $M$ be a compact smooth orientable surface without boundary and let $X$ be a smooth vector field on $M$ with only isolated zeros. Then the sum of the Poincaré–Hopf indices of all zeros equals the Euler characteristic of $M$:

```math
\sum_{p \in \mathrm{Zero}(X)} \mathrm{ind}_X(p) = \chi(M).
```

### 9.1 Application to the Poincaré Sphere $S^2$
For the Poincaré compactification ($p = q = 1$) of a polynomial vector field with isolated singularities (`sing_inf = false`), $M = S^2$ has Euler characteristic $\chi(S^2) = 2$. Every finite singularity $p \in \mathbb{R}^2$ lifts to two antipodal points $p_+ \in S^2_+$ and $p_- = A(p_+) \in S^2_-$, where $A(X, Y, Z) = (-X, -Y, -Z)$.

*Index invariance under antipodal lift:* In dimension $2$, the antipodal map $A$ conjugates the Jacobian $J \mapsto (DA)\thinspace J\thinspace (DA)^{-1}$, preserving $\mathrm{ind}(p)$. Moreover, multiplying the vector field by the antipodal parity factor $(-1)^{d-1}$ multiplies the $2 \times 2$ Jacobian by $(-1)^{d-1}$, whose determinant picks up $\big((-1)^{d-1}\big)^2 = +1$. Thus every finite singularity contributes *twice* its planar index to the sphere sum, whereas infinite singularities on $S^1_\infty = \lbrace Z = 0\rbrace$ are already enumerated in antipodal pairs across $(U_1, V_1)$ and the origins of $(U_2, V_2)$.

Accordingly, `PoincareHopfCheck::compute` verifies the exact global invariant:

```math
2 \sum_{p \in \mathbb{R}^2} \mathrm{ind}(p) + \sum_{q \in S^1_\infty} \mathrm{ind}(q) = 2.
```

### 9.2 Local Index Assignment (`Singularity::poincare_index`)

| Singularity Class | Index $\mathrm{ind}(p)$ | Justification |
|---|---|---|
| Hyperbolic Saddle | $-1$ | $\mathrm{sgn}\thinspace \det J = -1$ |
| Node / Strong Focus / Weak Focus / Center | $+1$ | $\mathrm{sgn}\thinspace \det J = +1$ (for center, $e = 0, h = 0$) |
| Semi-Elementary (`stype1 ∈ 1..4`) | $0$ | Saddle-node: $e = 0, h = 2 \implies 1 + (0 - 2)/2 = 0$ |
| Semi-Elementary (`stype1 ∈ {5, 8}`) | $+1$ | Topological node |
| Semi-Elementary (`stype1 ∈ {6, 7}`) | $-1$ | Topological saddle |
| Non-Elementary (blow-up) | $1 + \frac{e - h}{2}$ | Bendixson index formula (§8) |

*Note on semi-elementary saddle-nodes:* A saddle-node consists of two hyperbolic sectors ($h = 2$) and one parabolic sector ($e = 0$), yielding $\mathrm{ind}(p) = 1 + (0 - 2)/2 = 0$ by the Bendixson index formula.

### 9.3 Applicability & Diagnostic Interpretation
The check is marked `applicable = true` only when:
1. Study mode is `StudyType::All` (both finite and infinite singularities analyzed),
2. Compactification is standard Poincaré $(p, q) = (1, 1)$, and
3. `sing_inf == false` (no line of singularities at infinity).

Whenever `sphere_sum != 2`, it flags a topological discrepancy indicating a missed root, insufficient numeric working precision (`precision0`), an unresolved degenerate singularity (`max_level`), or an extreme scale issue.

---

## 10. Numerical Integration & Implicit Curve Tracing

### 10.1 Dormand–Prince DOP853 (Primary) & Fehlberg RK7(8) Adaptive Integrators
**Implementation:** `crates/p4-ode/src/dop853.rs`, `crates/p4-ode/src/integrator.rs`
**References:** [Dormand–Prince 1980; Hairer–Nørsett–Wanner 1993, Ch. II.5–II.6; Fehlberg 1968]

Global orbits, blow-up local trajectories, and Poincaré return maps use the **Dormand–Prince 8(5,3) (`DOP853`)** embedded Runge–Kutta integrator (`Dop853Stepper`) with **First-Same-As-Last (FSAL)** stage reuse and **7th-order continuous dense output**. Fehlberg's 13-stage RK7(8) pair (`rk78_step`) remains available for reference comparisons and benchmarks.

- **Main step (12 stages, 11 new RHS calls after FSAL):** Starting from cached $k_0 = f(y_0)$ (reset upon any chart switch, cylinder transition, antipodal jump, piecewise crossing, or time-direction reversal), DOP853 computes internal stages $k_1, \dots, k_{11}$ from the tableau $(A_{\text{main}}, c)$, advances $y_1 = y_0 + h\sum_{j=0}^{11} b_j k_j$, and evaluates $k_{12} = f(y_1)$ which is cached as the next step's $k_0$.
- **Combined 5th/3rd-order error estimator:** With scale $\text{sc}_k = \text{tol}(1 + 10^{-2}\max(|y_{0,k}|, |y_{1,k}|))$ and embedded weights $E_5, E_3$ over $k_0, \dots, k_{12}$:

```math
e_5 = \sum_{k=1}^{2}\left(\frac{\sum_{j=0}^{12} E_{5,j}\, k_{j,k}}{\text{sc}_k}\right)^2, \qquad e_3 = \sum_{k=1}^{2}\left(\frac{\sum_{j=0}^{12} E_{3,j}\, k_{j,k}}{\text{sc}_k}\right)^2,
```

```math
\text{err} = |h|\,\frac{e_5}{\sqrt{2\,(e_5 + 0.01\,e_3)}}.
```

- **Step-size control & safety guards:** Steps are accepted when $\text{err} \le 1$ (or $|h| \le h_{\min}$), with step multiplier $\mathrm{clamp}(0.9\,\text{err}^{-1/8},\, 0.2,\, 6.0)$ bounded to $[h_{\min}, h_{\max}]$ and a hard retry cap `MAX_RK_RETRIES = 64`. Any non-finite stage, state, or error norm shrinks $h$ or returns `Err(OdeError::NonFinite)`.
- **7th-order continuous dense output (`DenseOutput`):** When an event (switching-manifold crossing or Poincaré section return) is bracketed on a step, three additional stages $k_{13}, k_{14}, k_{15}$ are evaluated via $A_{\text{extra}}$ to assemble Hairer–Nørsett–Wanner's polynomial $r_0, \dots, r_7$ (where $r_0 = y_0$, $r_1 = y_1 - y_0$, $r_2 = h k_0 - r_1$, $r_3 = r_1 - h k_{12} - r_2$, and $r_{4+d} = h \sum_{j=0}^{15} D_{d,j} k_j$ for $d = 0, \dots, 3$):

```math
u(\theta) = r_0 + \theta\Big(r_1 + (1-\theta)\big(r_2 + \theta(r_3 + (1-\theta)(r_4 + \theta(r_5 + (1-\theta)(r_6 + \theta r_7))))\big)\Big), \qquad \theta \in [0, 1].
```

If any extra stage is non-finite, dense output falls back cleanly to the 4th-order cubic Hermite interpolant using $(r_0, \dots, r_3)$ with zero extra RHS evaluations.

For reference, `rk78_step` uses Fehlberg's 13-stage pair with local error $d = \frac{1}{2}\sum_{k=1}^2 |f_k - b_k|$, $e_3 = \text{tol}(1 + 10^{-2}\sum_{k=1}^2 |f_k|)$, and $h_{\text{next}} = 0.9\,h(e_3/d)^{1/8}$.

### 10.2 Bounded Brent's 1D Root-Finder
**Implementation:** `crates/p4-ode/src/integrator.rs`
**Reference:** [Brent 1973, Ch. 4]

For scalar root-finding on a sign-changing bracket $[a, b]$ with $g(a) g(b) \le 0$ (used for switching-manifold crossings and Poincaré return maps), `brent_root` combines inverse quadratic interpolation and secant steps safeguarded by bisection, enforcing an explicit `max_iters` bound and finiteness checks at every evaluation.

### 10.3 Global Orbits & Separatrices
**Implementation:** `crates/p4-ode/src/orbits.rs`, `crates/p4-ode/src/separatrices.rs`

- **Chart switching:** On Poincaré compactifications, integration switches automatically among $R^2, U_1, V_1, U_2, V_2$ using the $Z = \sqrt{2}/2$ threshold (§3.3). On PL compactifications, integration transitions smoothly between `PlFinite` ($x^2 + y^2 \le 1$) and `PlCylinder` ($r \le 1$).
- **GCF flow mode:** When `use_original_vf = true`, the compiled chart vector field is multiplied by the corresponding chart pullback of $G(x, y)$ (`gcf_bundles`), preserving true time orientation on both sides of $\lbrace G = 0\rbrace$.
- **Separatrix seeding:** For saddles and semi-elementary singularities, the exit parameter $t_{\text{exit}} > 0$ solving $t^2 + S(t)^2 = \varepsilon^2$ is found by bisection (64 iterations). P4 emits the local Taylor polynomial (or blow-down chain integrated with DOP853 for `NonElementary` points) out to radius $\varepsilon$, then continues globally with DOP853 (backward for stable branches, forward for unstable branches).
- **Dense-output event localization:** Switching-manifold crossings ($h_k(u(\theta)) = 0$) along an accepted step are localized directly on the 7th-order DOP853 continuous interpolant via bounded Brent root-finding (`max_iters = 64`).

### 10.4 Implicit Curve & Isocline Tracing
**Implementation:** `crates/p4-curves/src/tracer.rs`, `crates/p4-curves/src/charts.rs`
**References:** [Lorensen–Cline 1987; Nielson–Hamann 1991]

To trace algebraic curves $F(x, y) = 0$ (GCF curves, separating curves, arbitrary curves, and isoclines $Q - kP = 0$ or vertical nullclines $P = 0$):

1. **Square-free preprocessing:** Exact `RBig` inputs are decomposed via `square_free_poly2_rbig` (§1.1) before tracing each factor across $R^2$, $U_1/V_1/U_2/V_2$, and (for PL) the cylinder $G(r, \cos\theta, \sin\theta) = 0$.
2. **Coefficient normalization & adaptive quadtree:** Each factor is normalized by $\max|c_{ij}|$ and subdivided recursively (depths `initial_depth = 4` to `max_depth = 7`, capped at `200_000` nodes) wherever corners change sign, the center flips sign, $|F(c)| \le 0.8\thinspace \lVert\nabla F(c)\rVert\thinspace \text{diag}$, or a cell is near a singular point ($\nabla F \approx 0$).
3. **Marching Squares with asymptotic decider:** Extracts zero-crossing segments along leaf-cell edges [Lorensen–Cline 1987], resolving ambiguous saddle cases `5` and `10` using the midpoint sign [Nielson–Hamann 1991].
4. **1D safeguarded Newton–bisection edge root refinement:** Zero crossings along each canonically oriented Marching Squares cell edge $(p_0, v_0) \to (p_1, v_1)$ (left$\to$right, bottom$\to$top) are refined directly along the edge $p(t) = p_0 + t(p_1 - p_0)$ (up to 24 iterations, using $t - F/(\nabla F \cdot (p_1 - p_0))$ inside the sign-changing bracket and falling back to bisection), guaranteeing bit-for-bit identical endpoints across shared cell edges without inter-cell projection drift.
5. **Singular-point branch following (`find_singular_points_f64`):** For bivariate polynomial curves `trace_implicit_f64`, leaf cells flagged near-singular ($|F| \le 2\,\mathrm{diag}^2$ and $\lVert\nabla F\rVert < 0.5\,\mathrm{diag}$) are refined to solutions of $F = 0, \nabla F = 0$ using exact-Hessian 2D Newton with a damped Levenberg–Marquardt fallback on $[F, F_x, F_y]^\top$ for degenerate Hessians (cusps, tacnodes), accepting points with $|F| < 10^{-7}$ and $\lVert\nabla F\rVert < 10^{-5}$ and deduplicating within $2.5\,h_{\min}$. Around each singular point $p_s$ with exclusion radius $r_s = \min(2.5\,h_{\min},\, 0.4\,d_{\text{nearest}})$:
   - Sample $F$ at $512$ uniformly spaced angles on $\lVert p - p_s\rVert = r_s$ and refine every sign change via bisection to locate boundary exits $q_k$.
   - At each $q_k$, compute the outward unit tangent $\mathbf{t}_k$ (from $(-F_y, F_x)/\lVert\nabla F\rVert$ oriented outward) and the **vector curvature**

```math
\vec{\kappa}_k = -\frac{F_{xx}\,t_{k,x}^2 + 2 F_{xy}\,t_{k,x} t_{k,y} + F_{yy}\,t_{k,y}^2}{\lVert\nabla F\rVert^2}\,\nabla F.
```

   - Classify `SingularPointKind` (`Isolated` for 0 exits, `Cusp` for 2 exits with $\mathbf{t}_0\cdot\mathbf{t}_1 > 0.7$, `Tacnode` for 4 exits containing a parallel pair $\mathbf{t}_i\cdot\mathbf{t}_j > 0.92$, `Node` for 4 transverse exits, otherwise `HigherOrder`).
   - Trace each half-branch radially inward from $q_k$ to $p_s$ across decreasing radii with bounded angular Newton refinement ($\lvert\Delta\theta\rvert \le 0.08$ rad).
   - Pair opposite branches across $p_s$ by minimizing $(1 + \mathbf{t}_i\cdot\mathbf{t}_j) + 0.25\,\frac{\lVert\vec{\kappa}_i - \vec{\kappa}_j\rVert}{1 + \lVert\vec{\kappa}_i\rVert + \lVert\vec{\kappa}_j\rVert}$ (for $\mathbf{t}_i\cdot\mathbf{t}_j < -0.3$), ensuring nodal crossings go straight through and tacnodes preserve each smooth branch's curvature sign.
   - Suppress exterior Marching Squares segments strictly inside $D(p_s, r_s)$, snap crossing endpoints to $q_k$, stitch exterior segments preferring maximum tangent alignment $\mathbf{t}_{\text{prev}}\cdot\mathbf{t}_{\text{next}}$ at multi-way junctions, and splice the resolved singular branches seamlessly into continuous polylines.

*Scope note:* Resolution of isolated higher-multiplicity singular clusters separated by less than $2\,r_s$ falls back to unmerged radial half-branches terminating at $p_s$.

---

## 11. Piecewise-Smooth (P5) & Filippov Systems

**Implementation:** `crates/p4-ode/src/piecewise.rs`, `crates/p4-analysis/src/filippov.rs`, `crates/p4-engine/src/scene.rs`
**References:** [Filippov 1988; Kuznetsov–Rinaldi–Gragnani 2003; di Bernardo et al. 2008; Guardia–Seara–Teixeira 2011]

Consider two adjacent open regions $\Omega^+ = \lbrace h_k > 0\rbrace$ and $\Omega^- = \lbrace h_k < 0\rbrace$ separated by $\Sigma_k = \lbrace h_k(x, y) = 0\rbrace$ (agreeing on all other curves $h_j$, $j \neq k$), with smooth polynomial vector fields $f^+ = (P^+, Q^+)$ and $f^- = (P^-, Q^-)$.

- **Region encoding & virtual singularities:** Each open region is encoded by a sign vector $s \in \lbrace -1, +1\rbrace^M$ (`0` permitted on boundaries). Singularities located within spherical distance $< 10^{-8}$ of another piece or outside their owning region are tagged `is_virtual` in scene DTOs.

### 11.1 Lie Derivatives & Switching-Manifold Decomposition
Define the first Lie derivatives (directional derivatives normal to $\Sigma_k$):

```math
L_{f^+} h_k(x, y) = \nabla h_k(x, y) \cdot f^+(x, y), \qquad L_{f^-} h_k(x, y) = \nabla h_k(x, y) \cdot f^-(x, y).
```

At every regular point of $\Sigma_k$ ($\nabla h_k \neq 0$), `classify_lie_derivatives` partitions the switching manifold into four disjoint Filippov regimes (with tolerance $\tau = 10^{-7}$ in curve styling):

| Regime | Condition | Geometric Meaning |
|---|---|---|
| **Crossing** ($\Sigma^c$) | $L_{f^+} h_k \cdot L_{f^-} h_k > 0$ | Both fields point to the same side; orbits cross transversally |
| **Attracting Sliding** ($\Sigma^s$) | $L_{f^+} h_k < 0$ and $L_{f^-} h_k > 0$ | Both fields point toward $\Sigma_k$ |
| **Repelling Escaping** ($\Sigma^e$) | $L_{f^+} h_k > 0$ and $L_{f^-} h_k < 0$ | Both fields point away from $\Sigma_k$ |
| **Tangency / Fold** | $\lvert L_{f^+} h_k\rvert \le \tau$ or $\lvert L_{f^-} h_k\rvert \le \tau$ | At least one field is tangent to $\Sigma_k$ |

During integration, `PiecewiseSystem::detect_crossing` localizes the earliest sign change $h_k(p_0 + \alpha(p_1 - p_0)) = 0$ on $\alpha \in [0, 1]$ using bounded Brent root-finding (64 iterations). For visualization, `classify_separating_curve_polylines` splits traced separating curves into contiguous segments tagged by regime, sharing transition vertices so differently styled segments join seamlessly.

### 11.2 Filippov Convex-Combination Vector Field & Sliding-Mode Integration
On sliding and escaping regions ($\Sigma^s \cup \Sigma^e$), the unique convex combination $f_S = (1 - \lambda) f^- + \lambda f^+$ tangent to $\Sigma_k$ ($\nabla h_k \cdot f_S = 0$) is given by **Filippov's convention** [Filippov 1988]:

```math
f_S(x, y) = \frac{(L_{f^+} h_k)\,f^-(x, y) - (L_{f^-} h_k)\,f^+(x, y)}{L_{f^+} h_k - L_{f^-} h_k}, \qquad \lambda(x, y) = \frac{-L_{f^-} h_k}{L_{f^+} h_k - L_{f^-} h_k} \in [0, 1].
```

`integrate_orbit` (`crates/p4-ode/src/orbits.rs`) integrates trajectories directly along $\Sigma_k$ using `PiecewiseSystem::eval_filippov_sliding` (`crates/p4-ode/src/piecewise.rs`):
- **Entry rules:** When a forward trajectory (`dir = +1`) reaches $\Sigma^s$, or a backward trajectory (`dir = -1`) reaches $\Sigma^e$ (or is seeded directly on the manifold with $|h_k(p_0)| \le 10^{-9}$), integration transitions into sliding mode and resets the DOP853 FSAL cache. Reaching $\Sigma^s$ backward or $\Sigma^e$ forward halts with `StopReason::HitSliding` or `StopReason::HitEscaping` respectively.
- **Projected manifold integration:** Each DOP853 step evaluates $f_S$ at points projected onto $\Sigma_k$ via bounded exact-gradient Newton iterations (up to 8 iterations, guarding $\lVert\nabla h_k\rVert^2 < 10^{-24}$):
  $$p \leftarrow p - \frac{h_k(p)}{\lVert\nabla h_k(p)\rVert^2}\,\nabla h_k(p),$$
  and re-projects the accepted endpoint onto $\Sigma_k$ to eliminate numerical drift off curved switching manifolds.
- **Fold / tangency departure:** If $L_{f^+} h_k$ or $L_{f^-} h_k$ changes sign across a sliding step (violating $L_{f^+} h_k < 0 < L_{f^-} h_k$ on $\Sigma^s$ or $L_{f^-} h_k < 0 < L_{f^+} h_k$ on $\Sigma^e$), the exact fold point ($L_{f^\pm} h_k(u(\theta)) = 0$) is localized on the 7th-order DOP853 dense-output polynomial via bounded Brent root-finding, a `FilippovMode::Tangent` event is recorded, and integration exits smoothly into the departing open region $\Omega^\pm$ along the side normal plus flow tangent.
- **Pseudo-equilibrium termination:** Integration halts with `StopReason::HitPseudoEquilibrium` when $\lVert f_S\rVert \le 10^{-8}(\lVert f^+\rVert + \lVert f^-\rVert + 1)$ or when $f_S(p_{\text{prev}}) \cdot f_S(p_{\text{next}}) \le 0$ (localizing the sign reversal via dense-output Brent root-finding).
- **Secondary switching curves:** Intersections with another separating curve $h_j$ ($j \neq k$) along a sliding segment are localized on the dense output, updating the adjacent region pair `(vf_pos, vf_neg)` and either continuing in sliding mode or departing cleanly into the adjacent open region.

### 11.3 Fold / Tangency Points & Visibility (`filippov.rs`)
Fold points satisfy the bivariate polynomial system

```math
h_k(x, y) = 0, \qquad L_{f^\pm} h_k(x, y) = 0,
```

solved via `solve_bivariate_rbig` (or `solve_bivariate_mpf` for numeric inputs), filtering out curve singularities ($\lVert\nabla h_k\rVert \le 10^{-10}$) and genuine equilibria ($\lVert f^\pm\rVert \le 10^{-8}$).

- **Visibility (second Lie derivative):** Define $L_{f^\pm}^2 h_k = \nabla(L_{f^\pm} h_k) \cdot f^\pm$. Because $h_k > 0$ defines $\Omega^+$ and $h_k < 0$ defines $\Omega^-$:
  - An $`f^+`$-fold is **visible** iff $L_{f^+}^2 h_k > 0$ (the trajectory curves back into $\Omega^+$), and **invisible** otherwise.
  - An $`f^-`$-fold is **visible** iff $L_{f^-}^2 h_k < 0$ (the trajectory curves back into $\Omega^-$), and **invisible** otherwise.
- **Two-fold points:** If the opposite Lie derivative also vanishes ($|L_{f^\mp} h_k| \le 10^{-7}$), or if an $`f^+`$-fold and an $`f^-`$-fold coincide within Euclidean distance $10^{-5}$, the point is merged and classified as a **two-fold** point (`side = 0`, `two_fold = true`).

### 11.4 Pseudo-Equilibria & Tangential Stability (`filippov.rs`)
A **pseudo-equilibrium** is a point on $\Sigma^s \cup \Sigma^e$ where $f_S(x, y) = 0$, i.e., $f^+$ and $f^-$ are anti-parallel:

```math
h_k(x, y) = 0, \qquad P^+(x, y)\,Q^-(x, y) - Q^+(x, y)\,P^-(x, y) = 0,
```

filtered to strict sliding/escaping points satisfying $L_{f^+} h_k \cdot L_{f^-} h_k < -10^{-10}$ (and $\lVert\nabla h_k\rVert > 10^{-10}$).

Its 1D tangential stability eigenvalue $\lambda_S = \frac{d}{ds}(f_S \cdot \mathbf{T})$ along the unit curve tangent $\mathbf{T} = (-\partial_y h_k, \partial_x h_k)/\lVert\nabla h_k\rVert$ is estimated by symmetric finite difference across Newton-projected points $p_\pm = \Pi_{\Sigma_k}(p \pm \delta \mathbf{T})$ ($\delta = 10^{-5}$, 4 gradient-projection steps):

```math
\lambda_S \approx \frac{(f_S \cdot \mathbf{T})(p_+) - (f_S \cdot \mathbf{T})(p_-)}{\|p_+ - p_-\|}.
```

- **On $\Sigma^s$ (sliding):** $\lambda_S < 0 \implies$ stable sliding pseudo-node; $\lambda_S \ge 0 \implies$ sliding pseudo-saddle.
- **On $\Sigma^e$ (escaping):** $\lambda_S > 0 \implies$ unstable escaping pseudo-node; $\lambda_S \le 0 \implies$ escaping pseudo-saddle.

*Integration behavior:* Trajectories integrate forward along attracting sliding segments ($\Sigma^s$) and backward along repelling escaping segments ($\Sigma^e$) using the projected convex-combination field $f_S$ (§11.2), exiting cleanly at fold/tangency points (`FilippovMode::Tangent`) and terminating at pseudo-equilibria (`StopReason::HitPseudoEquilibrium`).

---

## 12. Limit Cycles, Compactified Transverse Sections, Return Map & Period

**Implementation:** `crates/p4-ode/src/limit_cycles.rs`
**References:** [Floquet 1883; Poincaré 1885; Brent 1973; Perko 2001, §3.4; Dumortier–Llibre–Artés 2006, Ch. 1]

### 12.1 Compactified Transverse Sections (`SectionSpace`)
A transverse Poincaré section is a line segment

```math
\Sigma = \{p(s) = p_0 + s(p_1 - p_0) : s \in [0, 1]\}
```

defined in any supported view coordinate space: Cartesian `R2`, compactified Poincaré/PL `Disc`, or a directional chart `U1`, `U2`, `V1`, `V2`. Each sample $p(s)$ is lifted to `SpherePoint` via `view_to_sphere` and integrated directly in the active chart (switching automatically across all Poincaré charts and the PL finite/cylinder boundary, while respecting piecewise separating-curve crossings).

### 12.2 Crossing Orientation & Step Bisection Localization
Let $d = p_1 - p_0$ and $\ell(q) = \frac{-d_y(q_x - p_{0,x}) + d_x(q_y - p_{0,y})}{\lVert d\rVert}$ be the signed normal distance to $\Sigma$ in view coordinates.
- An infinitesimal forward probe step $\Delta t = 10^{-6}/\lVert f\rVert$ establishes the initial normal velocity sign $\mathrm{sgn}(\dot{\ell}_0)$; sections where $|\dot{\ell}_0| < 10^{-10}$ (tangency) are skipped.
- Once the trajectory leaves a guard band $|\ell| > \max(10^{-4}\min(\lVert d\rVert, 1),\thinspace  10^{-7})$, the first return crossing with the **same** orientation sign is refined directly on the bracketing step's 7th-order DOP853 dense-output polynomial $u(\theta)$ via bounded Brent root-finding on $\theta \in [0, 1]$ (`max_iters = 48`, tolerance $10^{-12}$), returning the section parameter $P_\pm(s) \in \mathbb{R}$ without taking inner RK sub-steps.

### 12.3 Physical Period Recovery Across Rescaled Charts
Because compactification charts rescale time by a positive state-dependent factor $\alpha(y)$ ($dt_{\text{phys}} = \alpha(y)\thinspace d\tau_{\text{chart}}$), the true physical period $T$ of a closed orbit in original coordinates is recovered by accumulating the trapezoidal integral along every integration step:

```math
\Delta t_{\text{phys}} = |h_{\text{step}}|\,\frac{\alpha(y_{\text{prev}}) + \alpha(y_{\text{next}})}{2},
```

where:

| Chart | Rescaling Factor $\alpha(y)$ |
|---|---|
| Finite $R^2$ | $1$ |
| Poincaré $U_1, V_1, U_2, V_2$ | $\lvert z_2\rvert^{d - 1 - \mathbf{1}_{\text{singinf}} + \deg(G)}$ (with $\deg(G) = 0$ for reduced VF) |
| PL Cylinder $(r, \theta)$ | $r^{c + \deg_{p,q}(G)}\big(p\cos^2\theta + q\sin^2\theta\big)$ (with $\deg_{p,q}(G) = 0$ for reduced VF) |

*Note:* On the PL cylinder, $\dot{r}, \dot{\theta}$ are already multiplied by $r^c(p\cos^2\theta + q\sin^2\theta)$, and multiplying the original VF by $G$ introduces the additional factor $r^{\deg_{p,q}(G)}$.

### 12.4 Return-Map Inspection, Root-Finding & Floquet Multiplier
- **Return-map sampling (`inspect_limit_cycles`):** Evaluates both forward ($P_+$) and backward ($P_-$) first-return maps on a uniform grid of `grid_samples` points ($s_i = i/N$), recording the return parameter $P(s_i)$, displacement $g(s_i) = P(s_i) - s_i$, and period $T(s_i)$ (`ReturnMapSample`) for interactive inspection (`ReturnMapPlot.svelte`).
- **Fixed-point refinement:** Sign changes of $g(s) = P(s) - s$ between adjacent samples sharing the same crossing orientation are refined via bounded Brent's method (`max_iters = 48`, tolerance $`\max(\text{tol}, 10^{-10})`$). Candidates are accepted only if $`|P(s^\ast) - s^\ast| \le 10\,\text{tol}`$ and $\lVert f(s^\ast)\rVert > 10^{-6}$ (rejecting false crossings near equilibria), and deduplicated within $\Delta s < 10^{-3}$.
- **Floquet multiplier & stability:** For a periodic orbit $\gamma$ in $\mathbb{R}^2$, the unique nontrivial **Floquet multiplier** [Floquet 1883] equals the derivative of the Poincaré return map at the fixed point, $\mu = P_+'(s^\ast)$. P4 approximates $\mu$ by centered finite difference with $\epsilon = 10^{-4}$:
  $$\mu \approx \frac{P_+(s^\ast+ \epsilon) - P_+(s^\ast- \epsilon)}{2\epsilon}$$
  (falling back to the reciprocal backward derivative $\mu \approx \frac{2\epsilon}{P_-(s^\ast+ \epsilon) - P_-(s^\ast- \epsilon)}$ for strongly repelling cycles whose forward map diverges). Classification:
  - **Stable (attracting):** $|\mu| < 1 - 10^{-3}$ — traced **forward** (`dir = +1`).
  - **Unstable (repelling):** $|\mu| > 1 + 10^{-3}$ — traced **backward** (`dir = -1`) so numerical errors decay toward the cycle instead of diverging.
  - **Neutral (semi-stable / non-hyperbolic):** $\big||\mu| - 1\big| < 10^{-3}$.

*Precision note:* $\mu$ is a finite-difference approximation (not yet integrated from the variational equation); near-neutral cycles may exhibit sensitivity to `tol` and $\epsilon$.

---

## 13. Direction Field Pushforward, Evenly-Spaced Streamlines & Saddle Connection Detection

**Implementation:** `crates/p4-engine/src/session.rs`, `crates/p4-ode/src/portrait.rs`, `web/src/lib/renderer.ts`, `web/src/lib/exportSvg.ts`
**References:** [Markus 1954; Neumann 1975; Guckenheimer–Holmes 1983; Jobard–Lefer 1997; Kuznetsov 2004]

### 13.1 Projected Direction Field via Differential Pushforward
Given a view projection $\pi : S^2 \to \mathbb{R}^2$ (Poincaré disc, PL annulus, planar window, or directional chart), `compute_direction_field` renders the **normalized pushforward** $d\pi(X) / \lVert d\pi(X)\rVert$ uniformly across all compactifications:

1. Sample an $n \times n$ uniform grid of view points $(u_0, v_0)$ ($n \in [4, 40]$; on `ViewMode::Disc`, restrict to $u_0^2 + v_0^2 \le 0.94^2$).
2. Lift $p_0 = \pi^{-1}(u_0, v_0)$ via `view_to_sphere`, select the active chart, and evaluate $f = X(p_0)$ (skipping near-zero vectors $\lVert f\rVert < 10^{-10}$).
3. Take a normalized infinitesimal step $p_1 = p_0 + \Delta t\thinspace f$ with $\Delta t = 10^{-5}/\lVert f\rVert$, project $(u_1, v_1) = \pi(p_1)$, and emit the unit screen direction
   $$\mathbf{d} = \frac{(u_1 - u_0,\thinspace  v_1 - v_0)}{\|(u_1 - u_0,\thinspace  v_1 - v_0)\|}.$$

### 13.2 Arc-Length Trajectory Flow Arrows
Along each rendered polyline (`drawFlowArrows` in `renderer.ts` and SVG export), oriented arrowheads are placed at uniform screen-space arc-length intervals (spacing `120 px`, minimum polyline length `36 px`). Tangent vectors are multiplied by `flow_dir` ($\pm 1$) so backward-integrated segments (stable separatrices and repelling limit cycles) always point in the true **forward-time** direction of the ODE.

### 13.3 Evenly-Spaced Streamline Placement ("Auto Portrait")
By the **Markus–Neumann theorem** [Markus 1954; Neumann 1975], the topological equivalence class of a planar flow is determined by its **separatrix skeleton** (singularities, limit cycles, and separatrices). `compute_auto_portrait` adapts the **Jobard–Lefer** evenly-spaced streamline algorithm [Jobard–Lefer 1997] to respect this skeleton:

1. Compute and insert all singularities and separatrix traces into a 2D spatial hash grid with cell size
   $$d_{\text{sep}} = \text{span} \cdot \rho, \qquad \rho \in [0.03, 0.25] \quad (\text{default } 0.075),$$
   and stopping proximity threshold $d_{\text{test}} = 0.55\thinspace d_{\text{sep}}$, where $\text{span} = 2$ on `Disc`, $\max(\Delta x, \Delta y)$ on `Plane`, and $6$ on `Chart`.
2. Populate a FIFO seed queue with normal offsets $`p_i \pm 1.1\,d_{\text{sep}}\,\mathbf{n}_i`$ along computed separatrices (and $`1.15\,d_{\text{sep}}`$ along newly accepted orbits), followed by a $7 \times 7$ stratified fallback grid covering the view domain.
3. For each candidate seed lying at distance $\ge d_{\text{sep}}$ from all existing grid points (up to `max_orbits = 28`), integrate forward and backward (capped at 450 points per branch), trimming each branch when it approaches within $d_{\text{test}}$ of an existing streamline or closes back onto its own start within $0.6\thinspace d_{\text{test}}$.

### 13.4 Candidate Homoclinic & Heteroclinic Connection Detection
**References:** [Guckenheimer–Holmes 1983, Ch. 6; Kuznetsov 2004, Ch. 6]

A **homoclinic orbit** joins a saddle to itself; a **heteroclinic orbit** joins two distinct saddles. Because saddle connections are codimension-1 phenomena in generic systems, `detect_saddle_connections` acts as a fast geometric **candidate detector** in normalized Poincaré/PL disc coordinates:

1. Project every unstable separatrix trace $W^u$ (integrated forward, forward tangent $\mathbf{t}_u$) and stable separatrix trace $W^s$ (integrated backward, so forward flow tangent is $-\mathbf{t}_s$).
2. Exclude points within radius $r_{\min} = 0.06$ of each separatrix's originating singularity to ignore trivial self-intersection near the saddle.
3. Search subsampled pairs $(u_i, s_j)$ (up to ~250 samples per branch) satisfying both spatial proximity and forward-tangent alignment:
   $$\|u_i - s_j\|_2 \le \tau \quad (\text{default } \tau = 0.035), \qquad -\mathbf{t}_u(i) \cdot \mathbf{t}_s(j) \ge 0.85 \quad (\theta \lesssim 31.8^\circ).$$
4. Classify hits with `from_sing == to_sing` as `Homoclinic` and `from_sing != to_sing` as `Heteroclinic`, keeping the closest approach per pair and deduplicating midpoints within $4\tau$.

*Soundness note:* Proximity and tangent alignment provide *necessary numerical evidence* for a candidate saddle connection, not a rigorous proof (exact confirmation requires Melnikov theory, invariant integrals, or validated interval boundary-value methods).

---

## 14. Parametric Families & Interactive Bifurcation Exploration

**Implementation:** `web/src/lib/paramSliders.ts`, `web/src/components/ParameterSliders.svelte`, `web/src/App.svelte`
**References:** [Guckenheimer–Holmes 1983; Kuznetsov 2004; di Bernardo et al. 2008; Guardia–Seara–Teixeira 2011]

For polynomial families depending on real parameters $\mu \in \mathbb{R}^r$,

```math
\dot{x} = P(x, y; \mu), \qquad \dot{y} = Q(x, y; \mu),
```

P4's interactive parameter sliders enable real-time exploration of classical codimension-1 and codimension-2 bifurcations:
- **Saddle-node bifurcation:** Coalescence/annihilation of a saddle and node as $\Delta(\mu)$ passes through $0$ with $\rho(\mu) \neq 0$.
- **Andronov–Hopf bifurcation:** Sign change of $\rho(\mu)$ at a focus ($\Delta > 0, \sigma < 0$), with criticality (supercritical vs. subcritical) determined by the sign of the first focal value $V_3$ (§7).
- **Bautin (generalized Hopf) bifurcation:** Simultaneous vanishing of $\rho(\mu)$ and $V_3(\mu)$ with $V_5(\mu) \neq 0$, spawning a saddle-node bifurcation of limit cycles.
- **Homoclinic / heteroclinic saddle-loop bifurcations:** Creation or destruction of limit cycles as candidate saddle connections (§13.4) form and break.
- **Filippov boundary-equilibrium & grazing bifurcations:** Collisions of regular equilibria, folds, and pseudo-equilibria along $\Sigma_k$ (§11).

**Numerical hygiene (`paramSliders.ts`):**
- `parseNumericParam` restricts sliders strictly to finite decimal literals, leaving symbolic parameter expressions (such as `sqrt(2)` or `Pi/4`) untouched for exact `RBig`/`MpFloat` evaluation.
- `inferSliderBounds` selects decade-aligned min/max/step defaults around each parameter's magnitude.
- `formatParamValue` formats slider outputs to step-appropriate precision to suppress IEEE-754 trailing representation artifacts (e.g., `0.30000000000000004` $\to$ `"0.3"`).
- Each step (`bounce` or `wrap` animation) triggers a debounced full qualitative re-study — recomputing roots, Poincaré–Hopf index sum, Hamiltonian/Bendixson–Dulac diagnostics, Lyapunov constants, Filippov boundary points, and re-projecting active overlays.

---

## 15. Bibliography & Primary References

- **Aberth, O. (1973).** Iteration methods for finding all zeros of a polynomial simultaneously. *Mathematics of Computation*, 27(122), 339–344.
- **Andrew, A. M. (1979).** Another efficient algorithm for convex hulls in two dimensions. *Information Processing Letters*, 9(5), 216–219.
- **Andronov, A. A., Leontovich, E. A., Gordon, I. I., & Maier, A. G. (1973).** *Qualitative Theory of Second-Order Dynamic Systems*. Wiley, New York.
- **Bautin, N. N. (1952).** On the number of limit cycles which appear with the variation of coefficients from an equilibrium position of focus or center type. *Matematicheskii Sbornik*, 30(72), 181–196. (English transl. *AMS Translations*, Ser. 1, 5, 396–413, 1962.)
- **Bendixson, I. (1901).** Sur les courbes définies par des équations différentielles. *Acta Mathematica*, 24, 1–88.
- **di Bernardo, M., Budd, C. J., Champneys, A. R., & Kowalczyk, P. (2008).** *Piecewise-Smooth Dynamical Systems: Theory and Applications*. Applied Mathematical Sciences, Vol. 163, Springer, London.
- **Brent, R. P. (1973).** *Algorithms for Minimization Without Derivatives*. Prentice-Hall, Englewood Cliffs, NJ.
- **Brunella, M., & Miari, M. (1990).** Topological equivalence of a plane vector field with its principal part defined through Newton polyhedra. *Journal of Differential Equations*, 85(2), 338–366.
- **Carr, J. (1981).** *Applications of Centre Manifold Theory*. Applied Mathematical Sciences, Vol. 35, Springer, New York.
- **Cauchy, A.-L. (1829).** *Exercices de Mathématiques*, Vol. 4. De Bure Frères, Paris.
- **Collins, G. E. (1971).** The calculation of multivariate polynomial resultants. *Journal of the ACM*, 18(4), 515–532.
- **Collins, G. E. (1975).** Quantifier elimination for real closed fields by cylindrical algebraic decomposition. In *Automata Theory and Formal Languages*, LNCS 33, Springer, 134–183.
- **Cox, D. A., Little, J., & O'Shea, D. (2015).** *Ideals, Varieties, and Algorithms* (4th ed.). Springer, Cham.
- **Della Dora, J., Dicrescenzo, C., & Duval, D. (1985).** About a new method for computing in algebraic number fields. In *EUROCAL '85*, LNCS 204, Springer, 289–290.
- **Dormand, J. R., & Prince, P. J. (1980).** A family of embedded Runge–Kutta formulae. *Journal of Computational and Applied Mathematics*, 6(1), 19–26.
- **Dulac, H. (1937).** Recherche des cycles limites. *Comptes Rendus de l'Académie des Sciences*, 204, 1703–1706.
- **Dumortier, F. (1977).** Singularities of vector fields on the plane. *Journal of Differential Equations*, 23(1), 53–106.
- **Dumortier, F., Llibre, J., & Artés, J. C. (2006).** *Qualitative Theory of Planar Differential Systems*. Universitext, Springer, Berlin.
- **Ehrlich, L. W. (1967).** A modified Newton method for polynomials. *Communications of the ACM*, 10(2), 107–108.
- **Fehlberg, E. (1968).** Classical fifth-, sixth-, seventh-, and eighth-order Runge–Kutta formulas with stepsize control. *NASA Technical Report* R-287.
- **Filippov, A. F. (1988).** *Differential Equations with Discontinuous Righthand Sides*. Mathematics and Its Applications, Vol. 18, Kluwer, Dordrecht.
- **Floquet, G. (1883).** Sur les équations différentielles linéaires à coefficients périodiques. *Annales Scientifiques de l'École Normale Supérieure*, 12, 47–88.
- **Grobman, D. M. (1959).** Homeomorphism of systems of differential equations. *Doklady Akademii Nauk SSSR*, 128(5), 880–881.
- **Guardia, M., Seara, T. M., & Teixeira, M. A. (2011).** Generic bifurcations of low codimension of planar Filippov systems. *Journal of Differential Equations*, 250(4), 1967–2023.
- **Guckenheimer, J., & Holmes, P. (1983).** *Nonlinear Oscillations, Dynamical Systems, and Bifurcations of Vector Fields*. Applied Mathematical Sciences, Vol. 42, Springer, New York.
- **Hairer, E., Nørsett, S. P., & Wanner, G. (1993).** *Solving Ordinary Differential Equations I: Nonstiff Problems* (2nd ed.). Springer Series in Computational Mathematics, Vol. 8, Springer, Berlin.
- **Hartman, P. (1960).** A lemma in the theory of structural stability of differential equations. *Proceedings of the AMS*, 11(4), 610–620.
- **Hopf, H. (1926).** Vektorfelder in $n$-dimensionalen Mannigfaltigkeiten. *Mathematische Annalen*, 96, 225–249.
- **Jobard, B., & Lefer, W. (1997).** Creating evenly-spaced streamlines of arbitrary density. In *Visualization in Scientific Computing '97*, Eurographics, Springer, Vienna, 43–55.
- **Krawczyk, R. (1969).** Newton-Algorithmen zur Bestimmung von Nullstellen mit Fehlerschranken. *Computing*, 4(3), 187–201.
- **Kuznetsov, Yu. A. (2004).** *Elements of Applied Bifurcation Theory* (3rd ed.). Applied Mathematical Sciences, Vol. 112, Springer, New York.
- **Kuznetsov, Yu. A., Rinaldi, S., & Gragnani, A. (2003).** One-parameter bifurcations in planar Filippov systems. *International Journal of Bifurcation and Chaos*, 13(8), 2157–2188.
- **Lorensen, W. E., & Cline, H. E. (1987).** Marching cubes: A high resolution 3D surface construction algorithm. *Computer Graphics (SIGGRAPH '87)*, 21(4), 163–169.
- **Lyapunov, A. M. (1892).** *The General Problem of the Stability of Motion*. Kharkov. (English transl. *International Journal of Control*, 55(3), 531–773, 1992.)
- **Markus, L. (1954).** Global structure of ordinary differential equations in the plane. *Transactions of the AMS*, 76(1), 127–148.
- **Milnor, J. (1965).** *Topology from the Differentiable Viewpoint*. University Press of Virginia, Charlottesville.
- **Moore, R. E. (1966).** *Interval Analysis*. Prentice-Hall, Englewood Cliffs, NJ.
- **Neumann, D. A. (1975).** Classification of continuous flows on 2-manifolds. *Proceedings of the AMS*, 48(1), 73–81.
- **Nielson, G. M., & Hamann, B. (1991).** The asymptotic decider: Resolving the ambiguity in marching cubes. In *Proc. IEEE Visualization '91*, 83–91.
- **Parrilo, P. A. (2003).** Semidefinite programming relaxations for semialgebraic problems. *Mathematical Programming*, 96(2), 293–320.
- **Perko, L. (2001).** *Differential Equations and Dynamical Systems* (3rd ed.). Texts in Applied Mathematics, Vol. 7, Springer, New York.
- **Poincaré, H. (1881–1886).** Mémoire sur les courbes définies par une équation différentielle (I–IV). *Journal de Mathématiques Pures et Appliquées*, Sér. 3, 7 (1881), 375–422; 8 (1882), 251–296; Sér. 4, 1 (1885), 167–244; 2 (1886), 151–217.
- **Rouillier, F. (1999).** Solving zero-dimensional systems through the rational univariate representation. *Applicable Algebra in Engineering, Communication and Computing*, 9(5), 433–461.
- **Seidenberg, A. (1968).** Reduction of singularities of the differential equation $A\thinspace dy = B\thinspace dx$. *American Journal of Mathematics*, 90(1), 248–269.
- **Sibirskii, K. S. (1965).** On the number of limit cycles in the neighborhood of a singular point. *Differential Equations*, 1, 36–47.
- **Sturm, C. (1829).** Mémoire sur la résolution des équations numériques. *Bulletin des Sciences de Férussac*, 11, 419–422.
- **Yun, D. Y. Y. (1976).** On square-free decomposition algorithms. In *Proc. 3rd ACM Symposium on Symbolic and Algebraic Computation (SYMSAC '76)*, 26–35.

---

## Related Docs

- [`docs/development.md`](development.md) — pure-Rust crate map and build guide.
- [`docs/engineering-standards.md`](engineering-standards.md) — canonical ODE verification benchmarks and rigor rules.
- [`docs/standalone-tools.md`](standalone-tools.md) — pure-Rust `p4-tools` CLIs.
