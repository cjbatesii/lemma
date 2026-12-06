(* A reproducible analysis, run from the command line:

     lemma-console analyze.wl ../data/diabetes.csv bmi

   Loads the data, summarizes one column, lists its outliers and writes
   them to outliers.csv. Exits with code 2 if the column is missing. *)

Needs["Stats`Tools`"]

{file, col} = Rest[$ScriptCommandLine];
ds = Import[file, "Dataset"];
If[!MemberQ[Keys[First[Normal[ds]]], col],
  Print["No column ", col, " in ", file]; Exit[2]]

x = N[Normal[ds[All, col]]];
Print["Column ", col, " of ", file, ":"]
Print[summary[x]]

out = outliers[x];
Print[Length[out], " outliers beyond 2.5 standard deviations: ", Sort[out]]
Export["outliers.csv", Transpose[{Sort[out]}]];
Print["Wrote outliers.csv"]
