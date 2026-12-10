-- In the PDF, outputs are framed verbatim blocks under their input.
function CodeBlock(el)
  if el.classes:includes("output") then
    return pandoc.RawBlock("latex", "\\begin{lemmaout}\n" .. el.text .. "\n\\end{lemmaout}")
  end
end
function Image(el)
  if el.classes:includes("figure") then
    el.attributes["width"] = "62%"
  end
  return el
end
