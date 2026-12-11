# Graphics

Every plot in Lemma is an expression, `Graphics[...]` or `Graphics3D[...]`,
that the notebook draws as a picture. This chapter shows the plotting
functions, how to style a plot with options, and how to build and combine
pictures yourself.

## Plotting functions

`Plot` draws one or more functions of one variable:

```lemma
Plot[x^3 - 3 x, {x, -2.5, 2.5}]
```

Several functions go in a list, and `PlotLegends` labels them:

```lemma
Plot[{Sin[x], Sin[2 x], Sin[3 x]}, {x, 0, 2 Pi}, PlotLegends -> Automatic]
```

`Plot` chooses its points adaptively, adding more where the curve bends. It
also notices where a function jumps or blows up and does not join across:

```lemma
Plot[{Floor[x], 1/(x - 1)}, {x, -1, 3}]
```

Where a function is not real, nothing is drawn:

```lemma
Plot[Sqrt[4 - x^2], {x, -3, 3}, AspectRatio -> Automatic]
```

A function you define works the same way. If it needs a number to work
(here, a numerical integral), restrict its argument with `_?NumericQ` so that
`Plot` gives it numbers rather than the symbol x:

```lemma
erfLike[t_?NumericQ] := NIntegrate[Exp[-u^2], {u, 0, t}]
Plot[erfLike[t], {t, 0, 3}]
```

## Styling a plot

Options go at the end, as `name -> value`. The most useful are the range,
labels, frame and grid:

```lemma
Plot[Exp[-x/3] Cos[2 x], {x, 0, 10},
  PlotRange -> {-1, 1}, Frame -> True, FrameLabel -> {"time (s)", "amplitude"},
  PlotLabel -> "A damped oscillation", GridLines -> Automatic,
  PlotStyle -> Directive[Thick, Darker[Green]]]
```

`Filling` shades under a curve or between curves:

```lemma
Plot[{Sin[x], Cos[x]}, {x, 0, 2 Pi}, Filling -> {1 -> {2}}]
```

The [graphics reference](31-graphics.html) lists every option.

## Other kinds of plot

Parametric and polar curves:

```lemma
GraphicsRow[{ParametricPlot[{Cos[3 t], Sin[2 t]}, {t, 0, 2 Pi}], PolarPlot[1 + Cos[t], {t, 0, 2 Pi}]}]
```

Points and data:

```lemma
ListPlot[Table[{n, Prime[n]}, {n, 1, 50}], AxesLabel -> {"n", "nth prime"}]
ListLinePlot[Table[Sin[n/5.] + Cos[n/3.], {n, 0, 100}]]
```

Functions of two variables, as contours, densities or surfaces:

```lemma
ContourPlot[x^2 - y^2, {x, -2, 2}, {y, -2, 2}, ColorFunction -> "TemperatureMap"]
ContourPlot[{x^2 + y^2 == 4, y == x^2 - 1}, {x, -3, 3}, {y, -3, 3}]
Plot3D[Exp[-(x^2 + y^2)] Cos[2 x], {x, -2, 2}, {y, -2, 2}]
```

The second contour plot draws curves where equations hold: its crossing points
are the solutions of the two equations together.

## Combining plots

Because plots are expressions, they can be stored and combined. `Show`
overlays them, using the first one's options:

```lemma
data = Table[{x, Sin[x] + 0.2 Cos[7 x]}, {x, 0, 6, 0.25}];
Show[ListPlot[data], Plot[Sin[x], {x, 0, 6}]]
```

`GraphicsRow`, or simply a list of plots, puts them side by side:

```lemma
Table[Plot[Sin[k x], {x, 0, Pi}, ImageSize -> Small, PlotLabel -> k], {k, 1, 3}]
```

## Drawing with primitives

`Graphics` draws a list of primitives: points, lines, polygons, circles,
disks, rectangles, arrows and text. Colors and other directives apply to
what follows them in the list.

```lemma
Graphics[{
  LightBlue, Disk[{0, 0}, 1],
  Black, Circle[{0, 0}, 1],
  Red, Thick, Line[{{0, 0}, {Cos[Pi/3], Sin[Pi/3]}}],
  Blue, Arrow[{{0, 0}, {1.2, 0}}],
  Black, Text["θ", {0.25, 0.12}]},
  Axes -> True]
```

`Table` generates many primitives at once:

```lemma
Graphics[Table[{Hue[k/12], Disk[{Cos[2 Pi k/12], Sin[2 Pi k/12]}, 0.2]}, {k, 0, 11}]]
```

In three dimensions:

```lemma
Graphics3D[{Opacity[0.6], Orange, Sphere[{0, 0, 0}, 1], Blue, Cylinder[{{0, 0, -1.5}, {0, 0, 1.5}}, 0.2]}]
```

## Interactive plots

`Manipulate` puts sliders on a plot. Moving a slider redraws it (in the
notebook; this manual shows the starting picture):

```{.lemma .noeval}
Manipulate[Plot[Sin[a x] Exp[-b x], {x, 0, 10}, PlotRange -> {-1, 1}], {a, 1, 5}, {b, 0, 1}]
```

## Saving pictures

`Export` writes a plot as an SVG file, which scales to any size without
blurring and opens in any browser; in the notebook, right-click a picture to
save it or copy it.

```{.lemma .noeval}
Export["damped.svg", Plot[Exp[-x/3] Cos[2 x], {x, 0, 10}]]
```
