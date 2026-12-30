//! Office Math (OMML, ECMA-376 Part 1 §22.1) read with `dojo_math::omml`.

use dojo_wordmodel::math::{Math, MathJc, MathProps};
use dojo_wordmodel::props::Rgb;

use crate::xml::{El, Node};

/// This reader's tree as `dojo-xml`'s, which `dojo_math::omml` reads. Both use the canonical
/// prefixes (`m:`, `w:`, `mc:`).
// shortcut: copies the equation's subtree; goes when the reader reads dojo_xml::El directly.
fn to_dojo(e: &El) -> dojo_xml::El {
    let mut out = dojo_xml::El { name: e.name.clone(), attrs: e.attrs.clone(), children: Vec::with_capacity(e.kids.len()) };
    for k in &e.kids {
        out.children.push(match k {
            Node::El(c) => dojo_xml::Node::El(to_dojo(c)),
            Node::Text(t) => dojo_xml::Node::Text(t.clone()),
        });
    }
    out
}

/// An `m:oMath` element as an equation (structure plus its source XML).
pub fn read_omath(e: &El, jc: MathJc) -> Math {
    dojo_math::omml::read_omath(&to_dojo(e), jc)
}

/// The colour every run of `math` shares, taken off the runs (the run around the equation
/// carries it).
pub fn lift_color(math: &mut Math) -> Option<Rgb> {
    dojo_math::omml::lift_color(math)
}

/// The justification an `m:oMathPara` gives its equations.
pub fn para_jc(para: &El) -> MathJc {
    dojo_math::omml::para_jc(&to_dojo(para))
}

/// `m:mathPr` in the settings part.
pub fn read_math_pr(e: &El) -> MathProps {
    dojo_math::omml::read_math_pr(&to_dojo(e))
}
