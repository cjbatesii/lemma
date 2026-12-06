(* Stats`Tools`: a small package of data helpers.
   Load it with Needs["Stats`Tools`"] from a notebook or script in the
   folder above Stats/. *)

BeginPackage["Stats`Tools`"]

zscores::usage = "zscores[list] standardizes a list: (x - mean) / standard deviation."
summary::usage = "summary[list] gives the count, mean, standard deviation, minimum and maximum. \
Option Digits -> n rounds to n decimal places (default 2)."
outliers::usage = "outliers[list] gives the values more than Cutoff standard deviations \
from the mean (default 2.5)."
summary::empty = "summary was given an empty list."

Options[summary] = {Digits -> 2};
Options[outliers] = {Cutoff -> 2.5};

Begin["`Private`"]

zscores[x_List] := (x - Mean[x]) / StandardDeviation[x]

summary[{}, OptionsPattern[]] := (Message[summary::empty]; $Failed)
summary[x_List, OptionsPattern[]] :=
  Module[{r = 10.^-OptionValue[Digits]},
    <|"n" -> Length[x], "mean" -> Round[Mean[x], r], "sd" -> Round[StandardDeviation[x], r],
      "min" -> Min[x], "max" -> Max[x]|>]

outliers[x_List, OptionsPattern[]] := Pick[x, Thread[Abs[zscores[x]] > OptionValue[Cutoff]]]

End[]
EndPackage[]
