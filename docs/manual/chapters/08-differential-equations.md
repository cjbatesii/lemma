# Differential equations

`DSolve` finds formulas for the solutions of ordinary differential
equations; `NDSolve` computes solutions numerically when there is no formula,
or when a number is all you need. Both take equations written with `y[x]`,
`y'[x]` and `y''[x]`.

## Exact solutions

A first-order equation, y′ = −2xy:

```lemma
DSolve[y'[x] == -2 x y[x], y[x], x]
```

`C[1]` is the arbitrary constant. An initial condition fixes it:

```lemma
DSolve[{y'[x] == -2 x y[x], y[0] == 3}, y[x], x]
```

Asking for `y` rather than `y[x]` gives a pure function, which is easier to
use afterwards: it can be evaluated, differentiated and plotted.

```lemma
sol = DSolve[{y'[x] == -2 x y[x], y[0] == 3}, y, x]
y[1] /. sol
y'[x] + 2 x y[x] /. sol // Simplify
```

The last line checks the solution: substituting it into the equation gives
zero.

`DSolveValue` returns the solution itself, without the rule:

```lemma
DSolveValue[{y''[x] + y[x] == 0, y[0] == 1, y'[0] == 0}, y[x], x]
```

### Second-order linear equations

A damped, driven oscillator, x″ + 2x′ + 5x = cos t:

```lemma
DSolve[x''[t] + 2 x'[t] + 5 x[t] == Cos[t], x[t], t]
```

The answer is a decaying solution of the homogeneous equation plus a steady
oscillation at the driving frequency. With the oscillator starting at rest:

```lemma
xs = DSolveValue[{x''[t] + 2 x'[t] + 5 x[t] == Cos[t], x[0] == 0, x'[0] == 0}, x[t], t];
Plot[xs, {t, 0, 15}]
```

### Systems

Linear systems with constant coefficients are solved with the matrix
exponential. A predator–prey model linearized near its equilibrium:

```lemma
DSolve[{u'[t] == v[t], v'[t] == -4 u[t]}, {u[t], v[t]}, t]
```

### What DSolve handles

Linear equations with constant coefficients of any order (right-hand sides
by undetermined coefficients or variation of parameters), first-order linear
equations, Cauchy–Euler equations, equations missing y or x, and first-order
equations that are separable, exact, Bernoulli or homogeneous. Every general
solution is substituted back into its equation before it is returned. An
equation outside these classes is returned unevaluated; `NDSolve` can still
solve it numerically.

## Numerical solutions

`NDSolve` solves an initial value problem over an interval and gives an
`InterpolatingFunction`, which works like any other function. The pendulum
equation θ″ = −sin θ has no elementary solution:

```lemma
th = NDSolveValue[{q''[t] == -Sin[q[t]], q[0] == 2, q'[0] == 0}, q, {t, 0, 20}]
th[5.]
Plot[{th[t], th'[t]}, {t, 0, 20}, PlotLegends -> {"angle", "angular velocity"}]
```

A pendulum swinging out to 2 radians has a longer period than the
small-angle value 2π. Its velocity is next zero when it reaches the other
side, half a period after it was let go, and `FindRoot` can find that moment
from the solution:

```lemma
half = t /. FindRoot[th'[t] == 0, {t, 4}]
2 half
2 Pi // N
```

A phase portrait plots the velocity against the angle:

```lemma
ParametricPlot[{th[t], th'[t]}, {t, 0, 20}, AxesLabel -> {"θ", "θ'"}]
```

### Systems and higher orders

The Lorenz equations, a famous chaotic system, as three first-order
equations:

```lemma
lor = NDSolve[{x'[t] == 10 (y[t] - x[t]), y'[t] == x[t] (28 - z[t]) - y[t], z'[t] == x[t] y[t] - 8/3 z[t],
    x[0] == 1, y[0] == 1, z[0] == 1}, {x, y, z}, {t, 0, 30}];
ParametricPlot3D[Evaluate[{x[t], y[t], z[t]} /. lor[[1]]], {t, 0, 30}]
```

### Accuracy

`NDSolve` uses an adaptive Dormand–Prince Runge–Kutta method that aims for
about 8 correct digits. `PrecisionGoal` and `AccuracyGoal` ask for more, and
an equation with a known solution shows the error:

```lemma
yn = NDSolveValue[{y'[x] == y[x], y[0] == 1}, y, {x, 0, 5}];
yn[5.] - Exp[5.]
yn = NDSolveValue[{y'[x] == y[x], y[0] == 1}, y, {x, 0, 5}, PrecisionGoal -> 13, AccuracyGoal -> 13];
yn[5.] - Exp[5.]
```

### Singularities and boundary values

A solution that blows up stops with a message where it does, rather than
returning nonsense:

```{.lemma .messages}
NDSolve[{y'[x] == 1 + y[x]^2, y[0] == 0}, y, {x, 0, 2}]
```

The exact solution is tan x, which is infinite at π/2 ≈ 1.5708.

Conditions at both ends of the interval make a boundary value problem, which
`NDSolve` solves by shooting. A cable hanging between two posts:

```lemma
cable = NDSolveValue[{h''[s] == 0.5 Sqrt[1 + h'[s]^2], h[0] == 2, h[4] == 2}, h, {s, 0, 4}];
cable[2.]
Plot[cable[s], {s, 0, 4}, PlotRange -> {0, 2.5}]
```
