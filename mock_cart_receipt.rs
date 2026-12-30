fn verify_cart(shop:u8, rows:&[(u8,u64,u64)], expected_shipping:u64, shown_shipping:u64, displayed:u64)->bool{
 if shop!=1&&shop!=2||rows.is_empty()||expected_shipping!=shown_shipping{return false;}
 let mut s=0u64;
 for &(r,q,u) in rows{
  if r!=shop||q==0{return false;}
  let Some(x)=q.checked_mul(u) else{return false;};
  let Some(y)=s.checked_add(x) else{return false;};
  s=y;
 }
 let Some(t)=s.checked_add(expected_shipping) else{return false;};
 t==displayed
}
#[cfg(test)]
mod case_1 {
use super::verify_cart;
#[test]
fn positive_cart() {
    let rows = [(1, 2, 300), (1, 3, 400)];
    assert!(verify_cart(1, &rows, 500, 500, 2300));
}
}
#[cfg(test)]
mod case_2 {
use super::verify_cart;
#[test]
fn rejects_row_shop_mismatch() {
    assert!(!verify_cart(1, &[(1, 1, 100), (2, 1, 200)], 50, 50, 350));
    assert!(!verify_cart(1, &[(2, 1, 100)], 50, 50, 150));
}
}
#[cfg(test)]
mod case_3 {
use super::verify_cart;
#[test]
fn negative_cases() {
    let rows = [(1, 1, 100)];
    assert!(!verify_cart(1, &rows, 10, 9, 110));
    assert!(!verify_cart(1, &rows, 10, 10, 111));
}
}
#[cfg(test)]
mod case_4 {
use super::verify_cart;
#[test]fn negative_cases(){assert!(!verify_cart(1,&[(1,0,10)],5,5,5));assert!(!verify_cart(1,&[(1,2,u64::MAX/2+1)],5,5,5));assert!(!verify_cart(1,&[(1,u64::MAX,1),(1,1,1)],5,5,5));}
}

#[test]
fn cart_max_boundary_ok() {
    assert!(verify_cart(
        2,
        &[(2u8, 2u64, 1u64), (2u8, 1u64, u64::MAX - 3)],
        1,
        1,
        u64::MAX
    ));
}

#[test]
fn cart_invalid_inputs_rejected() {
    assert!(!verify_cart(3, &[(3u8, 1u64, 1u64)], 0, 0, 1));
    assert!(!verify_cart(2, &[], 0, 0, 0));
    assert!(!verify_cart(2, &[(2u8, 1u64, u64::MAX - 5)], 10, 10, 0));
}
