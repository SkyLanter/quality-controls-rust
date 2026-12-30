fn receipt_gate(expected:&str,rows:&[(&str,&str,bool,bool)])->bool{
if expected.len()!=64||!expected.bytes().all(|c|matches!(c,b'0'..=b'9'|b'a'..=b'f')){return false}
let mut m=[false;3];
for &(k,d,p,s) in rows{
let i=match k{"browser"=>0,"rust"=>1,"contact"=>2,_=>return false};
if m[i]||!p||!s||d!=expected{return false}
m[i]=true
}
m==[true;3]
}

#[test]
fn t() {
    let d = "a".repeat(64);
    let expected = d.as_str();
    let rows = [("browser", expected, true, true), ("rust", expected, true, true), ("contact", expected, true, true)];
    assert!(receipt_gate(expected, &rows));
}

#[test]
fn malformed_guard() {
    const D: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let u = D.to_uppercase();
    let e = u.as_str();
    let b = ("browser", D, true, true);
    let r = ("rust", D, true, true);
    let c = ("contact", D, true, true);
    let o = ("other", D, true, true);
    assert!(!receipt_gate(e, &[("browser", e, true, true), ("rust", e, true, true), ("contact", e, true, true)]));
    assert!(!receipt_gate(D, &[b, r]));
    assert!(!receipt_gate(D, &[b, r, r, c]));
    assert!(!receipt_gate(D, &[b, r, c, o]));
}

#[test]
fn wrong_witness() {
    const E: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const D: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
    assert!(!receipt_gate(E, &[("browser", E, true, true), ("rust", D, true, true), ("contact", E, true, true)]));
    assert!(!receipt_gate(E, &[("browser", E, true, true), ("rust", E, false, true), ("contact", E, true, true)]));
    assert!(!receipt_gate(E, &[("browser", E, true, true), ("rust", E, true, false), ("contact", E, true, true)]));
}
