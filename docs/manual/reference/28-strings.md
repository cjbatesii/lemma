# Strings and text

Strings are written in double quotes, `"like this"`. Output shows them
without the quotes, as Mathematica does; `InputForm` shows the quotes.

### String
The head of a string, used in patterns: `x_String`.

```lemma
Head["text"]
Cases[{1, "a", b, "c"}, _String]
```

### StringQ
`True` for a string.

```lemma
StringQ /@ {"a", a, 1}
```

## Building strings

### StringJoin
`s1 <> s2 <> ...` or `StringJoin[s1, s2, ...]` joins strings; lists of
strings are joined too.

```lemma
"ab" <> "cd"
StringJoin[{"a", "b"}, "c"]
```

### StringRiffle
`StringRiffle[{s1, s2, ...}, sep]` joins strings with a separator between
them (a space if none is given).

```lemma
StringRiffle[{"a", "b", "c"}, ", "]
StringRiffle[{"x", "y"}]
```

### StringPadLeft, StringPadRight
Pad a string to a length with spaces, or with a given character; a longer
string is cut to the length (from the left by `StringPadLeft`).

```lemma
StringPadLeft["7", 3, "0"]
StringPadRight["ab", 5, "."]
StringPadLeft["abcdef", 3]
```

### ToString
`ToString[expr]` is the text of an expression as output shows it;
`ToString[expr, InputForm]` as you would type it.

```lemma
ToString[1/3] <> "!"
ToString[{1, 2}]
ToString["q", InputForm]
```

### ToExpression
`ToExpression[s]` reads a string as Lemma input and evaluates it.

```lemma
ToExpression["1 + 2"]
ToExpression["{a, b}"] // Length
```

### ToCharacterCode, FromCharacterCode
Unicode code points of a string's characters, and back.

```lemma
ToCharacterCode["AB"]
FromCharacterCode[{72, 105}]
```

## Taking strings apart

### StringLength
The number of characters.

```lemma
StringLength["hello"]
```

### StringTake, StringDrop
`StringTake[s, n]` is the first n characters (the last n if n is negative);
`StringTake[s, {m, n}]` characters m to n. `StringDrop` removes them.

```lemma
StringTake["hello", 3]
StringTake["hello", -2]
StringTake["hello", {2, 4}]
StringDrop["hello", 2]
```

### Characters
The characters of a string, as a list of one-character strings.

```lemma
Characters["abc"]
```

### StringSplit
`StringSplit[s]` splits at runs of whitespace; `StringSplit[s, sep]` at a
separator, which can be a string pattern. Empty pieces between adjacent
separators are kept.

```lemma
StringSplit["a b  c"]
StringSplit["a,b,,c", ","]
StringSplit["a1b22c", DigitCharacter..]
```

### StringReverse
The characters in reverse order.

```lemma
StringReverse["abc"]
```

### ToUpperCase, ToLowerCase
Change the case of the letters.

```lemma
ToUpperCase["Hi there"]
ToLowerCase["Hi there"]
```

### StringTrim
Removes whitespace from both ends (or a pattern, given as a second argument).

```lemma
StringTrim["  hi  "] <> "|"
StringTrim["--x--", "-"..]
```

## Testing strings

### StringMatchQ
`StringMatchQ[s, patt]` is `True` if the whole string matches a string
pattern. In a plain string pattern, `*` matches any characters and `@` any
characters other than upper-case letters.

```lemma
StringMatchQ["abc123", LetterCharacter.. ~~ DigitCharacter..]
StringMatchQ["report.csv", "*.csv"]
StringMatchQ["Hello", "h*", IgnoreCase -> True]
```

### StringContainsQ, StringStartsQ, StringEndsQ
Whether the pattern occurs anywhere, at the start, or at the end.

```lemma
StringContainsQ["hello", "ell"]
StringStartsQ["hello", "he"]
StringEndsQ["data.xlsx", ".xlsx"]
```

### DigitQ, LetterQ, UpperCaseQ, LowerCaseQ
`True` if every character is a digit, a letter, upper case or lower case.

```lemma
{DigitQ["123"], LetterQ["ab1"], UpperCaseQ["ABC"], LowerCaseQ["abc"]}
```

### IgnoreCase
The option `IgnoreCase -> True` makes the string functions treat upper and
lower case letters as the same.

```lemma
StringCount["Banana", "b", IgnoreCase -> True]
```

## Searching and replacing

### StringCases
`StringCases[s, patt]` lists the substrings that match, from left to right,
without overlaps; `StringCases[s, patt :> rhs]` transforms each match, with
the named parts of the pattern available.

```lemma
StringCases["x=1, y=22", DigitCharacter..]
StringCases["x=1, y=22", k : LetterCharacter ~~ "=" ~~ v : DigitCharacter.. :> k -> ToExpression[v]]
```

### StringCount
The number of matches.

```lemma
StringCount["banana", "an"]
```

### StringReplace
`StringReplace[s, patt -> new]` replaces every match; a list of rules applies
them together, the first matching rule winning at each position.

```lemma
StringReplace["hello", "l" -> "L"]
StringReplace["abc", {"a" -> "1", "c" -> "3"}]
StringReplace["a1b22", d : DigitCharacter.. :> "<" <> d <> ">"]
StringReplace["a   b", WhitespaceCharacter.. -> " "]
```

## String patterns

A string pattern is built from strings and the pieces below, joined with
`~~` (`StringExpression`). `_` matches one character, `__` one or more and
`___` zero or more; `p..` repeats p one or more times and `p...` zero or
more; `p | q` is either; `name : p` names the part a pattern matched.

### StringExpression
`a ~~ b ~~ ...` matches a followed by b.

```lemma
StringMatchQ["v2.1", "v" ~~ DigitCharacter ~~ "." ~~ DigitCharacter]
StringCases["a-b c-d", x_ ~~ "-" ~~ y_ :> y <> x]
```

### DigitCharacter, LetterCharacter, WordCharacter, WhitespaceCharacter
A single digit; a letter; a letter or digit; a space, tab or newline.

```lemma
StringCases["ab 12_c", WordCharacter..]
StringCases["a1 b2", LetterCharacter ~~ DigitCharacter]
```

### CharacterRange
`CharacterRange["a", "f"]` is the list of characters from a to f; in a
pattern, as any list of strings does, it matches any one of them.

```lemma
CharacterRange["a", "f"]
StringCases["#ff8800 and #abc", "#" ~~ (CharacterRange["a", "f"] | DigitCharacter)..]
```

### Except
`Except[p]` matches a single character that p does not match.

```lemma
StringCases["a1b2", Except[DigitCharacter]]
```

### Shortest
`Shortest[p]` matches as few characters as possible (patterns otherwise match
as many as they can).

```lemma
StringCases["<a><b>", "<" ~~ __ ~~ ">"]
StringCases["<a><b>", Shortest["<" ~~ __ ~~ ">"]]
```

### StartOfString, EndOfString, StartOfLine, EndOfLine, WordBoundary
Positions rather than characters: the ends of the string, the ends of a line,
and the boundary between a word and a non-word character.

```lemma
StringReplace["cat cut", StartOfString ~~ "c" -> "b"]
StringCases["one\ntwo", StartOfLine ~~ LetterCharacter]
StringReplace["the cat", WordBoundary ~~ "c" -> "C"]
```

### NumberString
Matches a number written as text, such as `"42"`, `"-3.5"` or `"1e-3"`.

```lemma
StringCases["x 3.5 y -2", NumberString]
StringMatchQ["3.14", NumberString]
```

### RegularExpression
`RegularExpression["regex"]` is a pattern written as a regular expression
(Rust's `regex` syntax, close to Perl's). Remember that a backslash in a
Lemma string is written `\\`.

```lemma
StringMatchQ["2024-03", RegularExpression["\\d{4}-\\d{2}"]]
StringCases["The cat sat", RegularExpression["[a-z]at"]]
```
