# Mathematical Theory & Algorithms in P4

> **Read this when:** implementing, verifying, or debugging coordinate compactifications, singularity classification, invariant/center manifolds, weak focus Lyapunov constants, blow-up desingularization, limit cycles, or piecewise vector fields.

---

## 1. Problem Statement

P4 studies the qualitative global phase portrait of real planar polynomial differential systems:

$$\dot{x} = P(x,y), \qquad \dot{y} = Q(x,y), \qquad P, Q \in \mathbb{R}[x,y].$$

In its **P5** extension (v8.0.x), the plane is partitioned by algebraic separating curves $h_1(x,y)=0, \dots, h_M(x,y)=0$, assigning a polynomial vector field $(P_k, Q_k)$ to each open region defined by a sign vector $s \in \{-1, +1\}^M$.

### Preprocessing: Common Factors (GCF) & Hamiltonian Check
- **Common factor removal (`crates/p4-poly/src/gcd.rs`):** Let $G = \gcd(P, Q)$. If $\deg(G) > 0$, the zero set $\{G(x,y) = 0\}$ is a curve of non-isolated singular points. P4 analyzes the **reduced** vector field $(P/G, Q/G)$ and records $G$ so trajectories can be plotted either with the reduced flow or the original flow (which reverses time direction wherever $G(x,y) < 0$).
  - Over $\mathbb{Q}[x,y]$ in exact mode, denominators are cleared via $l = \operatorname{lcm}(\operatorname{denom}(P), \operatorname{denom}(Q))$ and $G = \gcd(lP, lQ)/l$.
- **Hamiltonian test (`crates/p4-poly/src/gcd.rs`, `crates/p4-analysis/src/classify.rs`):** A planar system is Hamiltonian iff its divergence vanishes identically:
  $$\frac{\partial P}{\partial x} + \frac{\partial Q}{\partial y} \equiv 0.$$
  Its Hamiltonian is $H(x,y) = \int P\,dy + \int \left(-\frac{\partial}{\partial x}\int P\,dy - Q\right) dx$.

---

## 2. Poincaré Compactification ($p = q = 1$)

To study behavior at infinity, $\mathbb{R}^2$ is embedded as the plane $Z = 1$ tangent to the upper hemisphere $S^2_+ = \{(X,Y,Z) \in \mathbb{R}^3 : X^2 + Y^2 + Z^2 = 1,\, Z \ge 0\}$. Finite points correspond to $Z > 0$; the **equator at infinity** $S^1_\infty$ is $Z = 0$.

### Sphere ↔ Plane Maps (`crates/p4-ode/src/charts.rs`)
$$(X,Y,Z) = \frac{(x, y, 1)}{\sqrt{1 + x^2 + y^2}}, \qquad (x,y) = \left(\frac{X}{Z}, \frac{Y}{Z}\right).$$

### Local Tangent Charts & Desingularized Vector Fields (`crates/p4-poly/src/charts.rs`)
Let $d = \max(\deg P, \deg Q)$. After multiplying the induced vector field on $S^2_+$ by $Z^{d-1}$ to remove poles along $Z = 0$:

| Chart | Hemisphere | Substitution $(x, y)$ | Chart Coords $(z_1, z_2)$ | Desingularized ODE $(\dot{z}_1, \dot{z}_2)$ |
|---|---|---|---|---|
| $U_1$ | $X > 0$ | $(1/z_2,\, z_1/z_2)$ | $(Y/X,\, Z/X)$ | $\big(z_2^d(-z_1 P + Q),\; -z_2^{d+1} P\big)$ |
| $V_1$ | $X < 0$ | $(-1/z_2,\, z_1/z_2)$ | $(-Y/X,\, -Z/X)$ | $\big(z_2^d(z_1 P + Q),\; z_2^{d+1} P\big)$ |
| $U_2$ | $Y > 0$ | $(z_1/z_2,\, 1/z_2)$ | $(X/Y,\, Z/Y)$ | $\big(z_2^d(P - z_1 Q),\; -z_2^{d+1} Q\big)$ |
| $V_2$ | $Y < 0$ | $(z_1/z_2,\, -1/z_2)$ | $(-X/Y,\, -Z/Y)$ | $\big(z_2^d(P + z_1 Q),\; z_2^{d+1} Q\big)$ |

- **Antipodal charts ($UU_i, VV_i$):** Extend across $z_2 < 0$ by antipodal reflection, e.g. $VV_1(z_1, z_2) = -U_1(z_1, z_2)$.
- **Antipodal symmetry:** For $p = q = 1$, singular points on $V_i$ mirror those on $U_i$ with time direction multiplied by $(-1)^{d-1}$. In `crates/p4-analysis/src/infinity.rs`, `sdegree = 0` (`flow_sign = +1.0`) when $d - 1$ is even and `sdegree = 1` (`flow_sign = -1.0`) when $d - 1$ is odd.
- **Line of singularities at infinity (`singinf`):** Occurs when $f_{U_1}|_{z_2=0} \equiv (0,0)$, i.e. $x Q_d(x,y) - y P_d(x,y) \equiv 0$. All four charts are divided by an extra factor of $z_2$ (and `singinf = 1` is recorded). When integrating across $z_2 < 0$, the point jumps antipodally and reverses direction if $d - 1$ is odd.

### Display Disk Projection (`crates/p4-ode/src/charts.rs`)
Central projection from $(0, 0, P)$ with $P = \text{config\_projection\_} < 0$ (default $P = -1$, **stereographic**; $P = 0$ gives orthographic $(u,v) = (X,Y)$):

$$(u, v) = \frac{-P}{Z - P}(X, Y), \qquad k = \frac{\sqrt{P^2(1 - r^2) + r^2} - r^2}{P^2 + r^2}, \quad (X,Y,Z) = ((1+k)u, (1+k)v, -kP)$$

where $r^2 = u^2 + v^2 \le 1$.

### Chart-Switching Rule
- If $Z > \frac{\sqrt{2}}{2}$ (i.e., $x^2 + y^2 < 1$): use finite chart $R^2$.
- Else let $\theta = \operatorname{atan2}(|Y|, |X|) \in [0, \pi/2]$:
  - $\theta < \pi/4$: use $U_1$ ($X > 0$) or $V_1$ ($X < 0$).
  - $\theta \ge \pi/4$: use $U_2$ ($Y > 0$) or $V_2$ ($Y < 0$).

---

## 3. Poincaré–Lyapunov $(p, q)$ Compactification

For quasi-homogeneous systems (e.g., Liénard, Van der Pol, polynomial systems with unequal dominant balance in $x$ and $y$), assign positive integer weights $(p, q) \neq (1, 1)$.

Define the **$(p,q)$-quasi-homogeneous degree** of the vector field:
$$c = \max\!\big(\deg_{p,q}(P) - p,\; \deg_{p,q}(Q) - q\big), \qquad \deg_{p,q}(x^i y^j) = pi + qj.$$

### Domain Split (`SpherePoint` in `crates/p4-ode/src/charts.rs`)
The split is encoded safely at compile time with `SpherePoint::PlFinite([f64; 2])` and `SpherePoint::PlCylinder { r: f64, theta: f64 }` (replacing legacy raw `pcoord[0]` flags):
- **Finite unit disk** ($x^2 + y^2 \le 1$): `PlFinite([x, y])`.
- **Infinity cylinder** ($x^2 + y^2 > 1$): `PlCylinder { r, theta }` with $r \in [0, 1)$, related to $(x,y)$ by:
  $$x = \frac{\cos\theta}{r^p}, \qquad y = \frac{\sin\theta}{r^q}.$$
  Converting $R^2 \to \text{PL}$ solves $x^2 z^p + y^2 z^q - 1 = 0$ on $z \in [0, 1]$, then sets $r = \sqrt{z}$ and $\theta = \operatorname{atan2}(r^q y, r^p x)$.

### Directional Charts & Cylindrical ODE (`crates/p4-poly/src/charts.rs`)
- $U_1 / V_1$: $x = \pm z_2^{-p},\; y = z_1 z_2^{-q}$ (rescaled by $z_2^c$).
- $U_2 / V_2$: $x = z_1 z_2^{-p},\; y = \pm z_2^{-q}$ (rescaled by $z_2^c$).
- **Cylindrical chart:**
  $$\dot{r} = r^c\big(-r^{p+1}\cos\theta\,P - r^{q+1}\sin\theta\,Q\big), \qquad \dot{\theta} = r^c\big(-q r^p \sin\theta\,P + p r^q \cos\theta\,Q\big).$$
- **Loss of antipodal symmetry:** Because $(p,q) \neq (1,1)$ breaks reflection symmetry (and even $p$ or $q$ makes negative half-charts inaccessible), all four charts $U_1, V_1, U_2, V_2$ are solved and classified independently.

### Display Annulus Projection (`crates/p4-ode/src/charts.rs`)
With inner disk radius `PL_ANNULUS_RADIUS` $= 0.25$:
- Finite `PlFinite([x, y])` $\mapsto (R_0 x,\, R_0 y)$.
- Cylinder `PlCylinder { r, theta }` $\mapsto \sqrt{1 - (1 - R_0^2) r}\,(\cos\theta, \sin\theta)$ on the outer annulus $[R_0, 1]$, with inverse $r = \frac{1 - (u^2+v^2)}{1 - R_0^2}$.

---

## 4. Local Singularity Classification (`crates/p4-analysis/src/classify.rs`)

At an isolated singularity $(x_0, y_0)$, let the Jacobian be $J = \begin{pmatrix} a & b \\ c & d \end{pmatrix}$, with determinant $\Delta = ad - bc$, trace $\rho = a + d$, and discriminant $\sigma = \rho^2 - 4\Delta$:

| Condition | Type (`typ`) | Subclassification / Action |
|---|---|---|
| $\Delta < 0$ | **Hyperbolic Saddle** (`1`) | Diagonalize with eigenvectors $v_1, v_2$, normalize $\max|c_{ij}| = 1000$, compute invariant manifold Taylor series along both axes |
| $\Delta > 0,\; \sigma \ge 0$ | **Node** (`2`) | Stable (`-1`) if $\rho < 0$, unstable (`+1`) if $\rho > 0$ |
| $\Delta > 0,\; \sigma < 0,\; \rho \neq 0$ | **Strong Focus** (`4`) | Stable (`-1`) if $\rho < 0$, unstable (`+1`) if $\rho > 0$ |
| $\Delta > 0,\; \sigma < 0,\; \rho = 0$ | **Weak Focus / Center** (`3`) | Hamiltonian shortcut or Poincaré–Lyapunov focal values (§6) |
| $\Delta = 0,\; \rho \neq 0$ | **Semi-elementary** (`5`) | Center manifold $y = h(x)$ gives $\dot{x} = a_m x^m + \cdots$; classify `stype ∈ 1..8` below |
| $\Delta = 0,\; \rho = 0$ | **Non-elementary / Degenerate** (`6`) | Quasi-homogeneous directional blow-up desingularization (§7) |

### Semi-Elementary (Andronov–Leontovich) Classification (`stype ∈ 1..8`)
After diagonalizing so the $x$-axis is the center direction ($\lambda_1 = 0$) and the $y$-axis is hyperbolic ($\lambda_2 = \rho \neq 0$), restrict to the center manifold $y = h(x)$ to obtain the leading term $\dot{x}|_{y=h(x)} = a_m x^m + O(x^{m+1})$:

| Parity of $m$ | Sign of $a_m$ | Sign of $\lambda_2$ | `stype` | Topological Type |
|---|---|---|---|---|
| even | $a_m \ge 0$ | $\lambda_2 > 0$ / $\lambda_2 < 0$ | `1` / `2` | Saddle-node |
| even | $a_m < 0$ | $\lambda_2 > 0$ / $\lambda_2 < 0$ | `3` / `4` | Saddle-node |
| odd | $a_m \ge 0$ | $\lambda_2 > 0$ | `5` | Unstable node |
| odd | $a_m \ge 0$ | $\lambda_2 < 0$ | `6` | Saddle (unstable center) |
| odd | $a_m < 0$ | $\lambda_2 > 0$ | `7` | Saddle (stable center) |
| odd | $a_m < 0$ | $\lambda_2 < 0$ | `8` | Stable node |

### Infinite Singularities (`crates/p4-analysis/src/infinity.rs`)
When `singinf = 0`, the Jacobian at $(x_0, 0)$ on the equator $z_2 = 0$ is upper-triangular $\begin{pmatrix} L_1 & b \\ 0 & L_2 \end{pmatrix}$, so eigenvalues $L_1, L_2$ are read off directly without solving a quadratic. The equator itself is always an invariant manifold.

---

## 5. Invariant & Center Manifolds + Tangency Validation

- **Hyperbolic invariant manifold (`crates/p4-analysis/src/classify.rs`):** Given diagonalized $\dot{x} = L_1 x + \tilde{P}(x,y)$, $\dot{y} = L_2 y + \tilde{Q}(x,y)$, iteratively eliminate $y|_{x^k}$ via near-identity transformations $y = \bar{y} + \lambda_k x^k$ where:
  $$\lambda_k = \frac{[x^k]\text{vf}_2(x, 0)}{L_1 k - L_2}, \qquad \bar{y}' = \text{vf}_2(x, \bar{y} + \lambda_k x^k) - \lambda_k k x^{k-1} \bar{x}'.$$
- **Center manifold (`crates/p4-analysis/src/classify.rs`):** Same iteration with $L_1 = 0$, so $\lambda_k = -[x^k]\text{vf}_2(x,0) / L_2$, increasing degree automatically until $\dot{x}|_{y=h(x)} \not\equiv 0$.
- **Tangency validation (`crates/p4-analysis/src/separatrice.rs`):** Tests the candidate Taylor polynomial $y = S(x)$ out to radius $R = 1.5\varepsilon$ at 100 samples $t_i = (i+1) t^*/100$. Compares the directed vector-field angle $\theta_{\text{vec},i} = \operatorname{atan2}(Q, P)$ against the oriented tangent angle $\theta_{\text{sep},i} = \operatorname{atan2}(S'(t_i), 1) + c$ (where $c = \pi$ when flow moves toward $-x$, else $0$). Accepts iff the shortest circular difference satisfies $\Delta\theta_i \le 10^{-6}$ rad for all $i$.

---

## 6. Weak Focus & Poincaré–Lyapunov Constants (`crates/p4-analysis/src/lyapunov.rs`)

### Canonical Complex Form & Time-Reversal Sign
Translate $(x_0, y_0) \to (0,0)$. For linear part $(a_{10}x + a_{01}y,\; b_{10}x - a_{10}y)$, let $s = \sqrt{-a_{01}b_{10} - a_{10}^2}$. Apply:
$$\bar{x} = \frac{-b_{10}x + a_{10}y}{s}, \qquad \bar{y} = y, \qquad \tilde{t} = -s\,t.$$
This normalizes the linear part to $(-\bar{y}, \bar{x})$. Setting $z = \bar{x} + i\bar{y}$, $w = \bar{z} = \bar{x} - i\bar{y}$ yields:
$$\dot{z} = i z + F(z, \bar{z}), \qquad F(z, \bar{z}) = \sum_{m \ge 2} F_m(z, \bar{z}).$$
**Crucial sign convention:** Because $\tilde{t} = -st$ reverses time, Maple negates the returned value $V$: `lyp[1] < 0` ⇒ **unstable** (`stype = 1`), `lyp[1] > 0` ⇒ **stable** (`stype = -1`).

### Formal Integrating Factor Method
Seek a real formal series $M(z, \bar{z}) = 1 + \sum_{n \ge 1} M_n(z, \bar{z})$ ($M_n = \overline{M_n}$ homogeneous of degree $n$) such that:
$$\operatorname{div}(M X) = 2\,\operatorname{Re}\!\left(\partial_z\big(M(iz + F)\big)\right) = \sum_{k \ge 1} V_{2k+1}(z\bar{z})^k.$$
Equating homogeneous terms gives the recurrence:
$$M_n = -\sum_{j=0}^{n-1} \operatorname{Im}\!\Big(G\big(\partial_z(M_j F_{n+1-j})\big)\Big), \qquad G(c\,z^p\bar{z}^q) = \begin{cases} \frac{2}{p-q}\,c\,z^p\bar{z}^q & p \neq q, \\ 0 & p = q, \end{cases}$$
$$V_{\text{code}}(2k+1) = \sum_{j=0}^{2k-1} \operatorname{Re}\!\left[\partial_z(M_j F_{2k+1-j})\right]_{z^k\bar{z}^k} = \frac{1}{2} V_{2k+1}.$$
(The classical return-map constant is $L_k = \frac{2\pi}{k+1} V_{\text{code}}(2k+1)$.)

- **$O(k^2)$ DP implementation:** `crates/p4-analysis/src/lyapunov.rs` evaluates the recurrence directly in memory over generic scalar `T` (`f64`, `dashu-float` `MpFloat`, exact `dashu_ratio::RBig`), caching $M_1, \dots, M_{2k-1}$ in $O(k^2)$ polynomial operations and completely eliminating the legacy `sum<2k>.tab` disk files and $2^{2k-1}$ composition blow-up.
- **Consistent resonant handling:** Resonant terms ($p = q$) are consistently zeroed by `G` across all scalar backends.
- **Bautin / Sibirskii center bounds:**
  - Quadratic ($\deg F = 2$): checks $k \le 3$; $V_1 = V_2 = V_3 = 0 \implies$ **center** (`stype = 4`).
  - Linear + homogeneous cubic: checks $k \le 5$; $V_1 = \dots = V_5 = 0 \implies$ **center** (`stype = 4`).
  - General degree: checks up to `weakness_level`; if all vanish, reports undetermined weak focus (`stype = 0`).

---

## 7. Quasi-Homogeneous Directional Blow-Up (`crates/p4-analysis/src/blowup.rs`)

Implements Dumortier's desingularization algorithm (Dumortier–Llibre–Artés, *Qualitative Theory of Planar Differential Systems*):

1. **Newton polygon:** Map monomial $x^i y^j$ in $\dot{x}$ to $(i-1, j)$ and in $\dot{y}$ to $(i, j-1)$. Take the lower-left convex hull via an $O(N \log N)$ monotone chain (`newton_polygon`), choose the leading edge (`gamma_1`), and compute coprime positive weights $(\alpha, \beta)$ from $-(\Delta y)/(\Delta x) = \alpha/\beta$ and quasi-homogeneous degree $d = \alpha p_x + \beta p_y$.
2. **Directional pullback:**
   - $x$-direction ($\text{dir} \in \{+1, -1\}$): $x = \text{dir}\cdot \bar{x}^\alpha,\; y = \bar{x}^\beta \bar{y}$, divide by $\bar{x}^d$.
   - $y$-direction: conjugate the $x$-direction pullback with swap $(x,y) \mapsto (y,x)$ and weights $(\beta, \alpha, d)$.
3. **Exceptional divisor analysis:** Along $\bar{x} = 0$, solve the tangential characteristic polynomial `tg(y) = 0`. At each root $(0, y_0)$, eigenvalues are $L_1 = \text{pg}(y_0)$ (radial) and $L_2 = \text{tg}'(y_0)$ (tangential).
   - $L_1 = L_2 = 0$: recurse (`blowing_up2`).
   - Saddle / semi-hyperbolic / node: compute local manifold and record `stype ∈ 1..12`.
   - **Dicritical (star-like) case (`tg ≡ 0`):** solve contact points `pg(y) = 0` and recurse with `sing = true`, assigning `stype ∈ 13..16` (stops with error if still star-like after level 2).
4. **Blow-down chain:** Compose recorded steps backward:
   $$(x, y) \mapsto \big(x_0 + c_1 x^{d_1} y^{d_2},\; y_0 + c_2 x^{d_3} y^{d_4}\big).$$
5. **Sectors & Poincaré–Bendixson index:** Walk adjacent separatrices counterclockwise to classify each sector as hyperbolic (`HYP`), elliptic (`ELL`), or parabolic (`PAR`), and compute the index:
   $$i = 1 + \frac{e - h}{2}.$$
   For infinite degenerate points, separatrices are split by sign of $z_2$ between $U_i$ and antipodal $V_i$ charts.

---

## 8. Limit Cycles & Transverse Sections (`crates/p4-ode/src/limit_cycles.rs`)

Given a line segment $(p_0) \to (p_1)$, P4 computes signed Euclidean distance along the unit normal and tracks same-direction first-return intersections $P(s)$ along forward or backward RK7(8) integration:
- **Root-finding & stability (v9.0.0):** Brackets sign changes of $g(s) = P(s) - s$ across the sampled grid, refines each root with bounded **Brent's method**, estimates the Floquet multiplier $\mu = P'(s^*)$ to classify stability (`Stable` for $|\mu| < 1$, `Unstable` for $|\mu| > 1$, `Neutral` for $|\mu| \approx 1$), and integrates repelling cycles **backward** so trajectories stay on the cycle.
- **Planned follow-ups:** Period $T$ reporting, 1D return-map sparkline inspector, and transverse sections crossing compactified PO/PL charts are tracked in [`docs/next-steps-plan.md`](next-steps-plan.md).

---

## 9. Piecewise (P5) Systems (`crates/p4-ode/src/piecewise.rs`, `orbits.rs`)

- Each open region is encoded by a sign vector $s \in \{-1, +1\}^M$ across $M$ separating curves $h_k(x,y)=0$; curve segments allow $0$ for points lying on a boundary.
- Each singularity is tagged across all pieces using spherical distance $< 10^{-8}$ (`is_virtual` exposed in scene DTOs).
- **Exact crossings & Filippov classification (v9.0.0):** Detects switching-manifold crossings via bounded **Brent root-finding** along each step and classifies Lie derivatives $L_{f^\pm} h_k = \nabla h_k \cdot f^\pm$ into `Crossing`, `Sliding`, `Escaping`, or `Tangent`. Currently, hitting a `Sliding` or `Escaping` boundary stops integration (`StopReason::HitSliding` / `HitEscaping`); full Filippov sliding-mode integration, pseudo-equilibria, and fold/tangency visualization are tracked in [`docs/next-steps-plan.md`](next-steps-plan.md).

---

## Related Docs
- [`docs/development.md`](development.md) — pure-Rust crate map and build guide.
- [`docs/engineering-standards.md`](engineering-standards.md) — canonical ODE verification benchmarks and rigor rules.
- [`docs/next-steps-plan.md`](next-steps-plan.md) — post-v9.0 numerical and diagnostic enhancements.
- [`docs/numerical-core.md`](numerical-core.md) — *(archived)* legacy C++ implementation comparison.
- [`docs/symbolic-maple.md`](symbolic-maple.md) — *(archived)* legacy Maple procedure reference.
- [`docs/standalone-tools.md`](standalone-tools.md) — pure-Rust `p4-tools` CLIs and archived legacy tool notes.
