# Graphics

A plot is an ordinary expression, `Graphics[primitives, options]` or
`Graphics3D[...]`, printed as `-Graphics-` in text and drawn as a picture in
the notebook. Plots can therefore be stored in variables, combined with
`Show`, put side by side in a list or `GraphicsRow`, built by hand from
primitives, and written to SVG files with `Export`.

## Plotting functions

### Plot
`Plot[f, {x, xmin, xmax}]` plots a function; `Plot[{f1, f2, ...}, ...]`
several in different colors. Points are added where the curve bends; the
curve is left out where the function is not real, and broken at jumps and
poles. When there are spikes the vertical range follows the bulk of the
curve, and `PlotRange -> All` shows everything.

```lemma
Plot[Sin[x], {x, 0, 2 Pi}]
Plot[{Sin[x], Cos[x]}, {x, -Pi, Pi}, PlotLegends -> Automatic, Filling -> Axis]
Plot[Tan[x], {x, -3, 3}]
```

Functions Lemma can compile (arithmetic and the built-in functions) run as
fast machine code; anything else, such as `NIntegrate` or your own
`f[x_?NumericQ] := ...`, is evaluated point by point.

### ParametricPlot
`ParametricPlot[{fx, fy}, {t, tmin, tmax}]` plots a curve given by its x and
y coordinates.

```lemma
ParametricPlot[{Sin[3 t], Cos[4 t]}, {t, 0, 2 Pi}]
```

### PolarPlot
`PolarPlot[r, {t, tmin, tmax}]` plots a curve in polar coordinates.

```lemma
PolarPlot[Sin[5 t], {t, 0, Pi}]
```

### ListPlot, ListLinePlot
`ListPlot[{y1, y2, ...}]` plots values at x = 1, 2, …; `ListPlot[{{x1, y1},
...}]` plots points. `ListLinePlot` joins them with lines, as does
`Joined -> True`. Several data sets can be given in a list.

```lemma
ListPlot[Table[Prime[n], {n, 30}]]
ListLinePlot[{Accumulate[RandomInteger[{-1, 1}, 200]], Accumulate[RandomInteger[{-1, 1}, 200]]}]
```

### ContourPlot
`ContourPlot[f, {x, ...}, {y, ...}]` shades bands between contour lines of a
function of two variables. `ContourPlot[f == g, ...]` draws the curve where
the equation holds.

```lemma
ContourPlot[Sin[x] Cos[y], {x, -3, 3}, {y, -3, 3}]
ContourPlot[x^3 + y^3 == 3 x y, {x, -3, 3}, {y, -3, 3}]
```

### DensityPlot
`DensityPlot[f, {x, ...}, {y, ...}]` colors each point by the function's
value.

```lemma
DensityPlot[Sin[x y], {x, -3, 3}, {y, -3, 3}, ColorFunction -> "SunsetColors"]
```

### MatrixPlot
`MatrixPlot[m]` draws a matrix as a grid of colored cells, a heat map: useful
for a correlation matrix or a cohort table.

```lemma
MatrixPlot[Table[Sin[i j/10.], {i, 20}, {j, 30}]]
```

### Plot3D
`Plot3D[f, {x, ...}, {y, ...}]` draws a surface. In the notebook, drag it to
turn it; double-click to put it back.

```lemma
Plot3D[Sin[x] Cos[y], {x, -3, 3}, {y, -3, 3}]
```

### ParametricPlot3D
`ParametricPlot3D[{fx, fy, fz}, {t, ...}]` draws a curve in space, and with
two parameters `{u, ...}, {v, ...}` a surface.

```lemma
ParametricPlot3D[{Cos[t], Sin[t], t/5}, {t, 0, 6 Pi}]
```

### Charts of data
Charts of data are described with the data functions:
[DateListPlot](34-data.html#ref-DateListPlot),
[Histogram](35-statistics.html#ref-Histogram),
[BarChart](35-statistics.html#ref-BarChart) and
[BoxWhiskerChart](35-statistics.html#ref-BoxWhiskerChart).

## Combining graphics

### Show
`Show[g1, g2, ...]` draws graphics on top of each other, using the first
one's options; `Show[g, opts]` changes options.

```lemma
Show[Plot[Sin[x], {x, 0, 6}], ListPlot[Table[{x, Sin[x] + RandomReal[{-0.2, 0.2}]}, {x, 0, 6, 0.3}]]]
```

### GraphicsRow
`GraphicsRow[{g1, g2, ...}]` puts graphics side by side, as a list of
graphics in the output also does.

```lemma
GraphicsRow[{Plot[x^2, {x, -1, 1}], Plot[x^3, {x, -1, 1}]}]
```

## Building pictures

### Graphics, Graphics3D
`Graphics[{primitives and directives}, options]` draws two-dimensional
primitives; `Graphics3D` three-dimensional ones. Directives (colors,
thicknesses) apply to the primitives after them in the same list, and a
sublist keeps them to itself.

```lemma
Graphics[{Red, Disk[{0, 0}, 1], Blue, Thick, Circle[{1, 0}, 1], {Green, Point[{0, 0}]}}, Axes -> True]
```

### Point, Line, Polygon, Rectangle, Circle, Disk, Arrow, Text
`Point[{x, y}]`; `Line[{p1, p2, ...}]`; `Polygon[{p1, p2, ...}]` (with
`VertexColors -> {c1, ...}` for a color blended across it);
`Rectangle[{x1, y1}, {x2, y2}]`; `Circle[{x, y}, r]` and `Disk[{x, y}, r]`
(r can be `{rx, ry}` for an ellipse); `Arrow[{p1, p2}]`; `Text[expr, {x,
y}]`. Point, Line and Polygon also take a list of several.

```lemma
Graphics[{LightGray, Rectangle[{0, 0}, {2, 1}], Red, Arrow[{{0, 0}, {2, 1}}], Black, Text["corner", {2.1, 1.1}],
  Blue, Polygon[{{0, 1}, {0.5, 1.5}, {1, 1}}], Green, Line[{{0, -0.5}, {1, -0.2}, {2, -0.5}}]}]
Graphics[Polygon[{{0, 0}, {1, 0}, {0.5, 1}}, VertexColors -> {Red, Green, Blue}]]
```

### Sphere, Cuboid, Cylinder
Three-dimensional primitives: `Sphere[{x, y, z}, r]`, `Cuboid[{x1, y1, z1},
{x2, y2, z2}]` and `Cylinder[{{x1, y1, z1}, {x2, y2, z2}}, r]`. Point, Line
and Polygon work in 3D too.

```lemma
Graphics3D[{Orange, Sphere[{0, 0, 0}, 1], LightBlue, Cuboid[{1.5, -0.5, -0.5}, {2.5, 0.5, 0.5}], Cylinder[{{-2, 0, -1}, {-2, 0, 1}}, 0.5]}]
```

### GraphicsComplex
`GraphicsComplex[points, primitives]` lists the points once and refers to
them by number in the primitives, which is how surfaces are stored.

```lemma
Graphics[GraphicsComplex[{{0, 0}, {1, 0}, {1, 1}, {0, 1}}, {Line[{1, 2, 3, 4, 1}], Red, Point[{1, 3}]}]]
```

## Colors

### Named colors

| Name | Red, green, blue |
|---|---|
| `Red` | RGB 1, 0, 0 |
| `Green` | 0, 1, 0 |
| `Blue` | 0, 0, 1 |
| `Black` | 0, 0, 0 |
| `White` | 1, 1, 1 |
| `Gray` | 0.5, 0.5, 0.5 |
| `LightGray` | 0.85, 0.85, 0.85 |
| `DarkGray` | 0.3, 0.3, 0.3 |
| `Cyan` | 0, 1, 1 |
| `Magenta` | 1, 0, 1 |
| `Yellow` | 1, 1, 0 |
| `Orange` | 1, 0.5, 0 |
| `Brown` | 0.6, 0.4, 0.2 |
| `Pink` | 1, 0.5, 0.5 |
| `Purple` | 0.5, 0, 0.5 |
| `LightRed` | 1, 0.85, 0.85 |
| `LightGreen` | 0.88, 1, 0.88 |
| `LightBlue` | 0.87, 0.94, 1 |
| `LightYellow` | 1, 1, 0.85 |
| `LightOrange` | 1, 0.9, 0.8 |
| `LightPurple` | 0.94, 0.88, 0.94 |

```lemma
Red
Graphics[Table[{ {Red, Green, Blue, Orange, Purple, Brown, Pink, Cyan}[[i]], Disk[{i, 0}, 0.45]}, {i, 8}]]
```

### RGBColor, Hue, GrayLevel
`RGBColor[r, g, b]` with values from 0 to 1 (and an optional fourth for
opacity); `Hue[h]` goes round the color wheel as h goes from 0 to 1, and
`Hue[h, s, b]` sets saturation and brightness; `GrayLevel[g]` runs from black
(0) to white (1).

```lemma
Graphics[Table[{Hue[h], Disk[{10 h, 0}, 0.4]}, {h, 0, 1, 0.1}]]
```

### Lighter, Darker, Blend
`Lighter[c]` and `Darker[c]` mix a color with white or black (by a third, or
the fraction given); `Blend[{c1, c2}, t]` mixes two colors, `t` of the way
from the first to the second (halfway if t is left out).

```lemma
Lighter[Red]
Blend[{Red, Blue}, 0.25]
```

### Opacity
`Opacity[a]` makes what follows partly transparent, from 0 (invisible) to 1.

```lemma
Graphics[{Opacity[0.5], Red, Disk[{0, 0}], Blue, Disk[{1, 0}]}]
```

### ColorFunction
The option that colors density, contour, matrix and 3D plots: a gradient name,
or a function from a value between 0 and 1 to a color. The gradients are
`"Rainbow"`, `"TemperatureMap"`, `"SunsetColors"`, `"GrayTones"`,
`"BlueGreenYellow"`, `"AlpineColors"`, `"DeepSeaColors"` and `"FallColors"`.

```lemma
DensityPlot[x + y, {x, 0, 1}, {y, 0, 1}, ColorFunction -> "TemperatureMap"]
DensityPlot[x + y, {x, 0, 1}, {y, 0, 1}, ColorFunction -> (Hue[0.6, #, 1] &)]
```

## Lines and points

### Thickness, AbsoluteThickness, Thick, Thin
`Thickness[t]` sets line width as a fraction of the picture's width;
`AbsoluteThickness[d]` in printer's points. `Thick` and `Thin` are fixed
widths.

### Dashing, AbsoluteDashing, Dashed, Dotted, DotDashed
`Dashing[{d1, d2, ...}]` draws lines as dashes and gaps of the given lengths
(fractions of the width); `AbsoluteDashing` in points. `Dashed`, `Dotted` and
`DotDashed` are ready-made patterns.

### PointSize, AbsolutePointSize
The size of points, as a fraction of the width or in printer's points.

```lemma
Graphics[{Thick, Line[{{0, 0}, {4, 0}}], Dashed, Line[{{0, 1}, {4, 1}}], Dotted, Line[{{0, 2}, {4, 2}}],
  DotDashed, AbsoluteThickness[3], Line[{{0, 3}, {4, 3}}], PointSize[0.05], Point[{2, 4}]}]
```

### EdgeForm, FaceForm, Directive
`EdgeForm[d]` sets how the edges of polygons, disks and rectangles are drawn
(`EdgeForm[]` for none) and `FaceForm[d]` their insides. `Directive[d1, d2,
...]` combines directives into one, for use in an option such as
`PlotStyle`.

```lemma
Graphics[{EdgeForm[Directive[Thick, Black]], FaceForm[Yellow], Rectangle[{0, 0}, {2, 1}], EdgeForm[], Red, Disk[{3, 0.5}, 0.5]}]
Plot[{x, x^2}, {x, 0, 1}, PlotStyle -> {Directive[Red, Thick], Directive[Blue, Dashed]}]
```

### Style
`Style[expr, directives]` styles text in a graphic (a color, a size in points,
`Bold`, `Italic`).

```lemma
Plot[Sin[x], {x, 0, 6}, PlotLabel -> Style["A sine wave", Blue, 14]]
```

## Options

Options are given after the other arguments as `name -> value`. Most work in
every kind of plot.

| Option | Default | What it does |
|---|---|---|
| `PlotRange` | `Automatic` | the range shown: `All`, `{ymin, ymax}`, or `{{xmin, xmax}, {ymin, ymax}}` |
| `PlotRangePadding` | a little | space around the range; `None` for none, `Scaled[f]` as a fraction |
| `AspectRatio` | 1/1.618 | height over width; `Automatic` keeps one unit the same both ways |
| `Axes` | `True` for plots | draw the axes |
| `AxesLabel` | `None` | `{xlabel, ylabel}` |
| `AxesOrigin` | `Automatic` | where the axes cross |
| `Frame` | `False` | a box with ticks round the plot instead of axes |
| `FrameLabel` | `None` | `{bottom, left}` labels for the frame |
| `PlotLabel` | `None` | a title above the plot |
| `GridLines` | `None` | `Automatic`, or `{xs, ys}` |
| `Ticks` | `Automatic` | `{xticks, yticks}`; each a list of positions or `{position, label}` pairs |
| `ImageSize` | 400 | width in points, or `Tiny`, `Small`, `Medium` or `Large` (100, 200, 360, 576) |
| `Background` | `None` | a color behind the plot |
| `PlotStyle` | the palette | a directive, or a list for several curves |
| `PlotLegends` | `None` | `Automatic` (the expressions) or a list of labels |
| `PlotPoints` | depends | how many points to start sampling with |
| `MaxRecursion` | 6 | how many times `Plot` may subdivide where a curve bends |
| `Filling` | `None` | `Axis`, `Bottom`, `Top`, a number, or `{i -> {j}}` between curves |
| `FillingStyle` | a pale color | the color of the filling |
| `Exclusions` | `Automatic` | places to break the curve; `None` to join everything |
| `Joined` | `False` | join the points of `ListPlot` |
| `Contours` | `Automatic` | the number of contours, or a list of values (by default, about ten round values) |
| `ContourShading` | `Automatic` | `None` for lines only |
| `ContourStyle` | gray | the style of contour lines |
| `ColorFunction` | depends | see above |
| `Mesh` | `Automatic` | the grid lines on a surface; `None` for none, or a number |
| `MeshStyle` | gray | the style of the mesh |
| `BoxRatios` | `{1, 1, 0.4}` | the proportions of a 3D box |
| `Boxed` | `True` | draw the 3D box's edges |
| `ViewPoint` | `{1.3, -2.4, 2}` | where a 3D graphic is seen from: a point, or `Front`, `Back`, `Top`, `Bottom`, `Left`, `Right` |
| `VertexColors` | | colors at a polygon's corners |

### Axis, Bottom, Top
Values of `Filling`: fill to the axis, the bottom or the top of the plot.
`Top` and `Bottom` are also `ViewPoint` values.

```lemma
Plot[{Sin[x], Cos[x]}, {x, 0, 2 Pi}, Filling -> {1 -> Axis, 2 -> Top}]
```

### Scaled
`Scaled[f]` gives a size or position as a fraction of the plot range, as in
`PlotRangePadding -> Scaled[0.1]`.

### Tiny, Small, Medium, Large
Sizes for `ImageSize`.

```lemma
Plot[Sin[x], {x, 0, 2 Pi}, ImageSize -> Small, Frame -> True, FrameLabel -> {"x", "sin x"}, GridLines -> Automatic]
Plot3D[x y, {x, -1, 1}, {y, -1, 1}, Mesh -> None, BoxRatios -> {1, 1, 0.5}, Boxed -> False, ViewPoint -> Top, ImageSize -> Medium]
```

## Saving pictures

`Export["name.svg", g]` writes a graphic as an SVG file, which opens in any
browser and scales without blurring; in the notebook, right-click a graphic to
save it or copy it as SVG text. See [Export](34-data.html#ref-Export).
