//! Built-in functions. Each submodule exposes
//! `call(k, name, e) -> Option<R<Option<Expr>>>`: `None` when the name is not
//! one of its functions, otherwise the rewrite result (`Ok(None)` = leave
//! the expression unevaluated).

pub mod algebra;
pub mod arith;
pub mod control;
pub mod lists;
pub mod numtheory;
pub mod program;
pub mod strings;
pub mod strpat;

use crate::eval::attr::*;
use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    if let Some(r) = crate::stats::call_first(k, name, e) {
        return r;
    }
    if let Some(r) = arith::call(k, name, e) {
        return r;
    }
    if let Some(r) = control::call(k, name, e) {
        return r;
    }
    if let Some(r) = lists::call(k, name, e) {
        return r;
    }
    if let Some(r) = numtheory::call(k, name, e) {
        return r;
    }
    if let Some(r) = strpat::call(k, name, e) {
        return r;
    }
    if let Some(r) = strings::call(k, name, e) {
        return r;
    }
    if let Some(r) = program::call(k, name, e) {
        return r;
    }
    if let Some(r) = algebra::call(k, name, e) {
        return r;
    }
    if let Some(r) = crate::algebra::sum::call(k, name, e) {
        return r;
    }
    if let Some(r) = crate::graphics::call(k, name, e) {
        return r;
    }
    if let Some(r) = crate::linalg::call(k, name, e) {
        return r;
    }
    if let Some(r) = crate::ode::call(k, name, e) {
        return r;
    }
    if let Some(r) = crate::stats::call(k, name, e) {
        return r;
    }
    Ok(None)
}

pub(crate) fn c(h: &str, args: Vec<Expr>) -> Expr {
    Expr::call(h, args)
}

fn plural(n: usize, w: &str) -> String {
    if n == 1 {
        format!("1 {}", w)
    } else {
        format!("{} {}s", n, w)
    }
}

/// Check the argument count; emits a message like Mathematica's f::argx.
/// The most elements one call may build (as `Range` always allowed): about
/// 1.6 GB of values. Past it a function gives a `toolong` message instead of
/// running the machine out of memory.
pub(crate) const MAX_ELEMENTS: i64 = 50_000_000;

/// True (after a message) when an array of these dimensions would be too big.
/// A zero dimension still counts as one, since the lists around it are built.
pub(crate) fn too_many(k: &mut Kernel, who: &str, dims: &[i64]) -> bool {
    let n = dims.iter().try_fold(1i64, |p, &d| p.checked_mul(d.max(1)));
    if n.is_none_or(|n| n > MAX_ELEMENTS) {
        k.message(who, "toolong", "That is too many elements.");
        return true;
    }
    false
}

pub(crate) fn argc(k: &mut Kernel, e: &Expr, n: usize) -> bool {
    argr(k, e, n, n)
}

pub(crate) fn argr(k: &mut Kernel, e: &Expr, min: usize, max: usize) -> bool {
    let got = e.args().len();
    if got >= min && got <= max {
        return true;
    }
    let name = e.head_name().unwrap_or("f").to_string();
    let expected = if min == max {
        format!("{} {} expected", plural(min, "argument"), if min == 1 { "is" } else { "are" })
    } else if max == usize::MAX {
        format!("at least {} expected", plural(min, "argument"))
    } else {
        format!("between {} and {} arguments are expected", min, max)
    };
    k.message(&name, "argx", &format!("{} called with {}; {}.", name, plural(got, "argument"), expected));
    false
}

pub const ATTRIBUTES: &[(&str, u32)] = &[
    ("Plus", FLAT | ORDERLESS | ONE_IDENTITY | LISTABLE | NUMERIC_FUNCTION),
    ("Times", FLAT | ORDERLESS | ONE_IDENTITY | LISTABLE | NUMERIC_FUNCTION),
    ("Power", LISTABLE | NUMERIC_FUNCTION | ONE_IDENTITY),
    ("Sqrt", LISTABLE | NUMERIC_FUNCTION),
    ("Exp", LISTABLE | NUMERIC_FUNCTION),
    ("Log", LISTABLE | NUMERIC_FUNCTION),
    ("Log10", LISTABLE | NUMERIC_FUNCTION),
    ("Boole", LISTABLE),
    ("ToUpperCase", LISTABLE),
    ("ToLowerCase", LISTABLE),
    ("StringLength", LISTABLE),
    ("StringReverse", LISTABLE),
    ("Characters", LISTABLE),
    ("Log2", LISTABLE | NUMERIC_FUNCTION),
    ("Sin", LISTABLE | NUMERIC_FUNCTION),
    ("Cos", LISTABLE | NUMERIC_FUNCTION),
    ("Tan", LISTABLE | NUMERIC_FUNCTION),
    ("Cot", LISTABLE | NUMERIC_FUNCTION),
    ("Sec", LISTABLE | NUMERIC_FUNCTION),
    ("Csc", LISTABLE | NUMERIC_FUNCTION),
    ("ArcSin", LISTABLE | NUMERIC_FUNCTION),
    ("ArcCos", LISTABLE | NUMERIC_FUNCTION),
    ("ArcTan", LISTABLE | NUMERIC_FUNCTION),
    ("Sinh", LISTABLE | NUMERIC_FUNCTION),
    ("Cosh", LISTABLE | NUMERIC_FUNCTION),
    ("Tanh", LISTABLE | NUMERIC_FUNCTION),
    ("Coth", LISTABLE | NUMERIC_FUNCTION),
    ("ArcSinh", LISTABLE | NUMERIC_FUNCTION),
    ("ArcCosh", LISTABLE | NUMERIC_FUNCTION),
    ("ArcTanh", LISTABLE | NUMERIC_FUNCTION),
    ("Zeta", LISTABLE | NUMERIC_FUNCTION),
    ("HarmonicNumber", LISTABLE | NUMERIC_FUNCTION),
    ("BernoulliB", LISTABLE),
    ("Sech", LISTABLE | NUMERIC_FUNCTION),
    ("Csch", LISTABLE | NUMERIC_FUNCTION),
    ("Abs", LISTABLE | NUMERIC_FUNCTION),
    ("Re", LISTABLE | NUMERIC_FUNCTION),
    ("Im", LISTABLE | NUMERIC_FUNCTION),
    ("Arg", LISTABLE | NUMERIC_FUNCTION),
    ("Conjugate", LISTABLE | NUMERIC_FUNCTION),
    ("Sign", LISTABLE | NUMERIC_FUNCTION),
    ("Floor", LISTABLE | NUMERIC_FUNCTION),
    ("Ceiling", LISTABLE | NUMERIC_FUNCTION),
    ("Round", LISTABLE | NUMERIC_FUNCTION),
    ("IntegerPart", LISTABLE | NUMERIC_FUNCTION),
    ("FractionalPart", LISTABLE | NUMERIC_FUNCTION),
    ("Mod", LISTABLE | NUMERIC_FUNCTION),
    ("Quotient", LISTABLE | NUMERIC_FUNCTION),
    ("Factorial", LISTABLE | NUMERIC_FUNCTION),
    ("Gamma", LISTABLE | NUMERIC_FUNCTION),
    ("Binomial", LISTABLE | NUMERIC_FUNCTION),
    ("Numerator", LISTABLE),
    ("Denominator", LISTABLE),
    ("GCD", FLAT | ORDERLESS | ONE_IDENTITY | LISTABLE),
    ("LCM", FLAT | ORDERLESS | ONE_IDENTITY | LISTABLE),
    ("Max", FLAT | ORDERLESS | ONE_IDENTITY | NUMERIC_FUNCTION),
    ("Min", FLAT | ORDERLESS | ONE_IDENTITY | NUMERIC_FUNCTION),
    ("PrimeQ", LISTABLE),
    ("Prime", LISTABLE),
    ("PrimePi", LISTABLE),
    ("NextPrime", LISTABLE),
    ("EulerPhi", LISTABLE),
    ("MoebiusMu", LISTABLE),
    ("Fibonacci", LISTABLE),
    ("DivisorSigma", LISTABLE),
    ("PowerMod", LISTABLE),
    ("JacobiSymbol", LISTABLE),
    ("Divisors", LISTABLE),
    ("IntegerDigits", LISTABLE),
    ("And", FLAT | HOLD_ALL | ONE_IDENTITY),
    ("Or", FLAT | HOLD_ALL | ONE_IDENTITY),
    ("Xor", FLAT | ORDERLESS | ONE_IDENTITY),
    ("If", HOLD_REST),
    ("Which", HOLD_ALL),
    ("Switch", HOLD_REST),
    ("Do", HOLD_ALL),
    ("For", HOLD_ALL),
    ("While", HOLD_ALL),
    ("Table", HOLD_ALL),
    ("Sum", HOLD_ALL),
    ("Product", HOLD_ALL),
    ("CompoundExpression", HOLD_ALL),
    ("Module", HOLD_ALL),
    ("Block", HOLD_ALL),
    ("With", HOLD_ALL),
    ("Function", HOLD_ALL),
    ("Set", HOLD_FIRST | SEQUENCE_HOLD),
    ("SetDelayed", HOLD_ALL | SEQUENCE_HOLD),
    ("Unset", HOLD_FIRST),
    ("Clear", HOLD_ALL),
    ("ClearAll", HOLD_ALL),
    ("Hold", HOLD_ALL),
    ("HoldForm", HOLD_ALL),
    ("HoldPattern", HOLD_ALL),
    ("HoldComplete", HOLD_ALL_COMPLETE),
    ("RuleDelayed", HOLD_REST | SEQUENCE_HOLD),
    ("Rule", SEQUENCE_HOLD),
    ("Condition", HOLD_ALL),
    ("Pattern", HOLD_FIRST),
    ("Timing", HOLD_ALL),
    ("Quiet", HOLD_ALL),
    ("AbsoluteTiming", HOLD_ALL),
    ("Attributes", HOLD_ALL),
    ("SetAttributes", HOLD_FIRST),
    ("ClearAttributes", HOLD_FIRST),
    ("Protect", HOLD_ALL),
    ("Unprotect", HOLD_ALL),
    ("Increment", HOLD_FIRST),
    ("Decrement", HOLD_FIRST),
    ("PreIncrement", HOLD_FIRST),
    ("PreDecrement", HOLD_FIRST),
    ("AddTo", HOLD_FIRST),
    ("SubtractFrom", HOLD_FIRST),
    ("TimesBy", HOLD_FIRST),
    ("DivideBy", HOLD_FIRST),
    ("AppendTo", HOLD_FIRST),
    ("PrependTo", HOLD_FIRST),
    ("Catch", HOLD_FIRST),
    ("Definition", HOLD_ALL),
    ("Dot", FLAT | ONE_IDENTITY),
    ("StringJoin", FLAT | ONE_IDENTITY),
    ("Unevaluated", HOLD_ALL_COMPLETE),
    ("Plot", HOLD_ALL),
    ("ParametricPlot", HOLD_ALL),
    ("PolarPlot", HOLD_ALL),
    ("ContourPlot", HOLD_ALL),
    ("DensityPlot", HOLD_ALL),
    ("Plot3D", HOLD_ALL),
    ("ParametricPlot3D", HOLD_ALL),
    ("Information", HOLD_ALL),
    ("MessageName", HOLD_FIRST),
    ("Message", HOLD_FIRST),
    ("Reap", HOLD_FIRST),
    ("Trace", HOLD_ALL),
    ("Manipulate", HOLD_ALL),
];

/// Every built-in symbol, so they can be Protected and shown as known in the notebook.
pub const NAMES: &[&str] = &[
    "Abs", "AbsoluteTiming", "Accumulate", "AddTo", "All", "Alternatives", "And", "Append", "AppendTo", "Apply",
    "ArcCos", "ArcSin", "ArcTan", "Array", "AtomQ", "Attributes", "Names", "Binomial", "Blank", "BlankNullSequence",
    "BlankSequence", "Block", "Boole", "Break", "Cases", "Catalan", "Catch", "Ceiling", "Characters", "Chop",
    "ChineseRemainder", "Clear", "ClearAll", "ClearAttributes", "Complement", "ComplexInfinity",
    "CompoundExpression", "Condition", "ConstantArray", "Continue", "Cos", "Cosh", "Cot", "Count", "Csc",
    "StringStartsQ", "StringEndsQ", "StringContainsQ", "IgnoreCase", "MapThread", "Inner", "Split", "SplitBy", "RandomSample", "RandomChoice", "TakeDrop",
    "Decrement", "Definition", "Degree", "DeleteCases", "DeleteDuplicates", "Denominator", "Depth",
    "Differences", "Divide", "DivideBy", "Divisors", "DivisorSigma", "Do", "Dot", "Drop", "E", "Echo",
    "Equal", "EulerGamma", "EulerPhi", "Evaluate", "EvenQ", "Exp", "ExtendedGCD", "FactorInteger",
    "Factorial", "False", "Fibonacci", "First", "FixedPoint", "FixedPointList", "Flatten", "Floor", "Fold",
    "FoldList", "For", "FractionalPart", "FreeQ", "FromCharacterCode", "FromDigits", "FullForm", "Function",
    "GCD", "GoldenRatio", "Greater", "GreaterEqual", "Head", "Hold", "HoldComplete", "HoldForm", "HoldPattern",
    "I", "Identity", "If", "Increment", "Indeterminate", "Infinity", "InputForm", "Integer", "IntegerDigits",
    "IntegerPart", "IntegerQ", "IntegerString", "Intersection", "JacobiSymbol", "Join", "Last", "LCM",
    "LeafCount", "Length", "Less", "LessEqual", "List", "ListQ", "Log", "Log10", "Log2", "Boole", "Map", "MapIndexed", "MatchQ",
    "MatrixForm", "MatrixQ", "Max", "Mean", "MemberQ", "Min", "Minus", "Mod", "Module", "MoebiusMu", "Most",
    "N", "Negative", "Nest", "NestList", "NestWhile", "NestWhileList", "NextPrime", "NonNegative", "NonPositive", "Not", "Null",
    "NumberQ", "Numerator", "NumericQ", "OddQ", "Optional", "Or", "OrderedQ", "Out", "Outer", "Part",
    "Partition", "Pattern", "PatternTest", "Permutations", "Pi", "Plus", "Position", "Positive", "Power",
    "PowerMod", "PreDecrement", "PreIncrement", "Prepend", "PrependTo", "Prime", "PrimePi", "PrimeQ", "Print",
    "Product", "Protect", "Quotient", "RandomInteger", "RandomReal", "Range", "Rational", "Real", "ReleaseHold",
    "Replace", "ReplaceAll", "ReplaceRepeated", "Rest", "Return", "Reverse", "Riffle", "Round", "Rule",
    "RuleDelayed", "SameQ", "Sec", "SeedRandom", "Select", "Sequence", "Set", "SetAttributes", "SetDelayed",
    "Sign", "Sin", "Sinh", "Slot", "SlotSequence", "Sort", "SortBy", "Span", "Sqrt", "String", "StringDrop",
    "StringJoin", "StringLength", "StringQ", "StringReplace", "StringReverse", "StringSplit", "StringTake",
    "Subsets", "Subtract", "SubtractFrom", "Sum", "Switch", "Symbol", "Table", "TableForm", "Take", "Tan",
    "Tanh", "Thread", "Throw", "Times", "TimesBy", "Timing", "ToCharacterCode", "ToExpression", "ToLowerCase",
    "ToString", "ToUpperCase", "Total", "Transpose", "True", "TrueQ", "Tuples", "Unevaluated", "Union",
    "Unequal", "Unprotect", "UnsameQ", "Unset", "VectorQ", "Verbatim", "Which", "While", "With", "Xor",
    // round two
    "Apart", "Cancel", "Coefficient", "CoefficientList", "Collect", "Coth", "Csch", "D", "Derivative", "Expand",
    "ExpandAll", "Exponent", "Factor", "FactorList", "FindRoot", "NSolve", "PolynomialGCD", "PolynomialLCM",
    "PolynomialQ", "PolynomialQuotient", "PolynomialRemainder", "Root", "Sech", "Simplify", "Solve", "Together",
    "Variables", "TrigReduce", "Quiet",
    // round three
    "Arg", "Complex", "Conjugate", "Im", "Re", "Normal", "O", "Series", "SeriesData", "Limit", "Direction",
    "Integrate", "NIntegrate", "ArcSinh", "ArcCosh", "ArcTanh", "Zeta", "BernoulliB", "HarmonicNumber",
    // round four
    "Graphics", "Graphics3D", "GraphicsComplex", "GraphicsRow", "Show", "Export", "Point", "Line", "Polygon",
    "Rectangle", "Circle", "Disk", "Text", "Arrow", "Sphere", "Cuboid", "Cylinder", "RGBColor", "Hue", "GrayLevel",
    "Opacity", "Thickness", "AbsoluteThickness", "Thick", "Thin", "Dashing", "AbsoluteDashing", "Dashed", "Dotted",
    "DotDashed", "PointSize", "AbsolutePointSize", "EdgeForm", "FaceForm", "Directive", "Style", "Lighter", "Darker",
    "Blend", "Red", "Green", "Blue", "Black", "White", "Gray", "LightGray", "DarkGray", "Cyan", "Magenta", "Yellow",
    "Brown", "Orange", "Pink", "Purple", "LightBlue", "LightRed", "LightGreen", "LightYellow", "LightOrange",
    "LightPurple", "Plot", "ParametricPlot", "PolarPlot", "ListPlot", "ListLinePlot", "ContourPlot", "DensityPlot",
    "Plot3D", "ParametricPlot3D", "PlotRange", "PlotRangePadding", "AspectRatio", "Axes", "AxesLabel", "AxesOrigin",
    "PlotLabel", "Frame", "FrameLabel", "GridLines", "ImageSize", "Background", "PlotStyle", "PlotPoints",
    "MaxRecursion", "PlotLegends", "Filling", "FillingStyle", "Exclusions", "Joined", "Mesh", "MeshStyle",
    "ColorFunction", "Contours", "ContourShading", "ContourStyle", "BoxRatios", "Boxed", "ViewPoint", "VertexColors",
    // round five
    "IdentityMatrix", "DiagonalMatrix", "Diagonal", "Tr", "Dimensions", "ArrayDepth", "UnitVector", "HilbertMatrix",
    "ConjugateTranspose", "Cross", "KroneckerProduct", "UpperTriangularize", "LowerTriangularize", "SquareMatrixQ",
    "SymmetricMatrixQ", "HermitianMatrixQ", "Det", "Inverse", "LinearSolve", "RowReduce", "MatrixRank", "NullSpace",
    "MatrixPower", "CharacteristicPolynomial", "PseudoInverse", "LeastSquares", "Eigenvalues", "Eigenvectors",
    "Eigensystem", "MatrixExp", "Norm", "Normalize", "Projection", "Orthogonalize", "SingularValueList",
    "SingularValueDecomposition", "QRDecomposition", "CholeskyDecomposition", "PositiveDefiniteMatrixQ",
    "TraditionalForm", "StandardForm", "TeXForm",
    // round seven
    "NDSolve", "NDSolveValue", "DSolve", "DSolveValue", "InterpolatingFunction", "Interpolation", "MaxSteps",
    "PrecisionGoal", "AccuracyGoal", "C",
    "Gamma", "Automatic", "None", "Full", "Scaled", "Axis", "Bottom", "Top", "Tiny", "Small", "Medium", "Large",
];
