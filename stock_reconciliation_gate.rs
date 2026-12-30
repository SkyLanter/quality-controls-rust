use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shop {
    Closet,
    Bloom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Stock,
    Order,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    CrossShop,
    MalformedSku,
    DuplicateSku,
    MissingPhoto,
    NegativeStock,
    ZeroOrder,
    MissingStock,
    AmbiguousStock,
    CumulativeBeyondAvailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub source: Source,
    pub row_index: usize,
    pub reason: Reason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockRow {
    pub shop: Shop,
    pub sku: String,
    pub stock: i64,
    pub photo_present: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLine {
    pub shop: Shop,
    pub sku: String,
    pub requested: u32,
}

fn is_valid_sku(sku: &str) -> bool {
    let bytes = sku.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && bytes
            .iter()
            .all(|&b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
}

pub fn check_stock(
    expected_shop: Shop,
    stock_rows: &[StockRow],
    order_lines: &[OrderLine],
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut seen_stock = BTreeSet::<(Shop, String)>::new();
    let mut stock_by_key = BTreeMap::<(Shop, String), Vec<usize>>::new();

    for (row_index, row) in stock_rows.iter().enumerate() {
        if row.shop != expected_shop {
            findings.push(Finding {
                source: Source::Stock,
                row_index,
                reason: Reason::CrossShop,
            });
        }

        let sku_valid = is_valid_sku(&row.sku);
        if !sku_valid {
            findings.push(Finding {
                source: Source::Stock,
                row_index,
                reason: Reason::MalformedSku,
            });
        }

        if !row.photo_present {
            findings.push(Finding {
                source: Source::Stock,
                row_index,
                reason: Reason::MissingPhoto,
            });
        }

        if row.stock < 0 {
            findings.push(Finding {
                source: Source::Stock,
                row_index,
                reason: Reason::NegativeStock,
            });
        }

        if sku_valid {
            let key = (row.shop, row.sku.clone());

            if !seen_stock.insert(key.clone()) {
                findings.push(Finding {
                    source: Source::Stock,
                    row_index,
                    reason: Reason::DuplicateSku,
                });
            }

            if row.shop == expected_shop {
                stock_by_key.entry(key).or_default().push(row_index);
            }
        }
    }

    let mut cumulative = BTreeMap::<(Shop, String), i64>::new();

    for (row_index, line) in order_lines.iter().enumerate() {
        let cross_shop = line.shop != expected_shop;
        if cross_shop {
            findings.push(Finding {
                source: Source::Order,
                row_index,
                reason: Reason::CrossShop,
            });
        }

        let sku_valid = is_valid_sku(&line.sku);
        if !sku_valid {
            findings.push(Finding {
                source: Source::Order,
                row_index,
                reason: Reason::MalformedSku,
            });
        }

        if line.requested == 0 {
            findings.push(Finding {
                source: Source::Order,
                row_index,
                reason: Reason::ZeroOrder,
            });
        }

        if cross_shop || !sku_valid {
            continue;
        }

        let key = (line.shop, line.sku.clone());
        let matching = match stock_by_key.get(&key) {
            Some(indices) => indices,
            None => {
                findings.push(Finding {
                    source: Source::Order,
                    row_index,
                    reason: Reason::MissingStock,
                });
                continue;
            }
        };

        if matching.len() > 1 {
            findings.push(Finding {
                source: Source::Order,
                row_index,
                reason: Reason::AmbiguousStock,
            });
            continue;
        }

        if line.requested == 0 {
            continue;
        }

        let available = stock_rows[matching[0]].stock.max(0);
        let entry = cumulative.entry(key).or_insert(0);
        let current = *entry;

        match current.checked_add(i64::from(line.requested)) {
            Some(next) => {
                *entry = next;
                if next > available {
                    findings.push(Finding {
                        source: Source::Order,
                        row_index,
                        reason: Reason::CumulativeBeyondAvailable,
                    });
                }
            }
            None => {
                *entry = i64::MAX;
                findings.push(Finding {
                    source: Source::Order,
                    row_index,
                    reason: Reason::CumulativeBeyondAvailable,
                });
            }
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock(shop: Shop, sku: &str, stock: i64, photo_present: bool) -> StockRow {
        StockRow {
            shop,
            sku: sku.to_string(),
            stock,
            photo_present,
        }
    }

    fn order(shop: Shop, sku: &str, requested: u32) -> OrderLine {
        OrderLine {
            shop,
            sku: sku.to_string(),
            requested,
        }
    }

    fn finding(source: Source, row_index: usize, reason: Reason) -> Finding {
        Finding {
            source,
            row_index,
            reason,
        }
    }

    #[test]
    fn valid_input_has_no_findings() {
        let stocks = vec![
            stock(Shop::Closet, "A-1", 5, true),
            stock(Shop::Closet, "B2", 3, true),
        ];
        let orders = vec![
            order(Shop::Closet, "A-1", 2),
            order(Shop::Closet, "A-1", 3),
            order(Shop::Closet, "B2", 1),
        ];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &orders),
            Vec::<Finding>::new()
        );
    }

    #[test]
    fn cross_shop_stock_and_order_rows_are_flagged() {
        let stocks = vec![
            stock(Shop::Closet, "A-1", 5, true),
            stock(Shop::Bloom, "A-1", 5, true),
            stock(Shop::Bloom, "B-2", 1, true),
        ];
        let orders = vec![
            order(Shop::Closet, "A-1", 1),
            order(Shop::Bloom, "A-1", 1),
        ];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &orders),
            vec![
                finding(Source::Stock, 1, Reason::CrossShop),
                finding(Source::Stock, 2, Reason::CrossShop),
                finding(Source::Order, 1, Reason::CrossShop),
            ]
        );
    }

    #[test]
    fn malformed_skus_are_flagged_on_both_sources() {
        let long_sku = "A".repeat(33);
        let stocks = vec![
            stock(Shop::Closet, "", 1, true),
            stock(Shop::Closet, "a-1", 1, true),
            stock(Shop::Closet, "A_1", 1, true),
            stock(Shop::Closet, &long_sku, 1, true),
            stock(Shop::Closet, "OK-1", 1, true),
        ];
        let orders = vec![
            order(Shop::Closet, "", 1),
            order(Shop::Closet, "a-1", 1),
            order(Shop::Closet, "A_1", 1),
            order(Shop::Closet, &long_sku, 1),
            order(Shop::Closet, "OK-1", 1),
        ];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &orders),
            vec![
                finding(Source::Stock, 0, Reason::MalformedSku),
                finding(Source::Stock, 1, Reason::MalformedSku),
                finding(Source::Stock, 2, Reason::MalformedSku),
                finding(Source::Stock, 3, Reason::MalformedSku),
                finding(Source::Order, 0, Reason::MalformedSku),
                finding(Source::Order, 1, Reason::MalformedSku),
                finding(Source::Order, 2, Reason::MalformedSku),
                finding(Source::Order, 3, Reason::MalformedSku),
            ]
        );
    }

    #[test]
    fn duplicate_sku_makes_matching_stock_ambiguous() {
        let stocks = vec![
            stock(Shop::Closet, "A-1", 5, true),
            stock(Shop::Closet, "A-1", 2, true),
        ];
        let orders = vec![order(Shop::Closet, "A-1", 1)];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &orders),
            vec![
                finding(Source::Stock, 1, Reason::DuplicateSku),
                finding(Source::Order, 0, Reason::AmbiguousStock),
            ]
        );
    }

    #[test]
    fn missing_photo_and_negative_stock_are_flagged() {
        let stocks = vec![
            stock(Shop::Closet, "A-1", 5, false),
            stock(Shop::Closet, "B-2", -1, true),
        ];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &[]),
            vec![
                finding(Source::Stock, 0, Reason::MissingPhoto),
                finding(Source::Stock, 1, Reason::NegativeStock),
            ]
        );
    }

    #[test]
    fn zero_order_is_flagged_and_does_not_consume_stock() {
        let stocks = vec![stock(Shop::Closet, "A-1", 1, true)];
        let orders = vec![
            order(Shop::Closet, "A-1", 0),
            order(Shop::Closet, "A-1", 1),
            order(Shop::Closet, "A-1", 1),
        ];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &orders),
            vec![
                finding(Source::Order, 0, Reason::ZeroOrder),
                finding(Source::Order, 2, Reason::CumulativeBeyondAvailable),
            ]
        );
    }

    #[test]
    fn missing_stock_is_flagged() {
        let stocks = vec![stock(Shop::Closet, "A-1", 1, true)];
        let orders = vec![order(Shop::Closet, "B-2", 1)];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &orders),
            vec![finding(Source::Order, 0, Reason::MissingStock)]
        );
    }

    #[test]
    fn cumulative_orders_beyond_available_are_flagged() {
        let stocks = vec![
            stock(Shop::Closet, "A-1", 5, true),
            stock(Shop::Closet, "B-2", 10, true),
        ];
        let orders = vec![
            order(Shop::Closet, "A-1", 3),
            order(Shop::Closet, "A-1", 2),
            order(Shop::Closet, "A-1", 1),
            order(Shop::Closet, "B-2", 10),
            order(Shop::Closet, "B-2", 1),
        ];

        assert_eq!(
            check_stock(Shop::Closet, &stocks, &orders),
            vec![
                finding(Source::Order, 2, Reason::CumulativeBeyondAvailable),
                finding(Source::Order, 4, Reason::CumulativeBeyondAvailable),
            ]
        );
    }

    #[test]
    fn exact_available_is_allowed_and_next_order_is_flagged() {
        let stocks = vec![
            stock(Shop::Closet, "A-1", 5, true),
            stock(Shop::Closet, "B-2", 2, true),
        ];

        let exact_orders = vec![
            order(Shop::Closet, "A-1", 5),
            order(Shop::Closet, "B-2", 2),
        ];
        assert_eq!(
            check_stock(Shop::Closet, &stocks, &exact_orders),
            Vec::<Finding>::new()
        );

        let over_orders = vec![
            order(Shop::Closet, "A-1", 5),
            order(Shop::Closet, "A-1", 1),
        ];
        assert_eq!(
            check_stock(Shop::Closet, &stocks, &over_orders),
            vec![finding(
                Source::Order,
                1,
                Reason::CumulativeBeyondAvailable
            )]
        );
    }

    #[test]
    fn findings_are_source_index_reason_only_and_inputs_are_unchanged() {
        let stocks = vec![
            stock(Shop::Closet, "A-1", 2, true),
            stock(Shop::Closet, "A-1", 4, true),
            stock(Shop::Closet, "B-2", 1, false),
        ];
        let orders = vec![
            order(Shop::Closet, "A-1", 1),
            order(Shop::Closet, "B-2", 0),
            order(Shop::Bloom, "B-2", 1),
        ];

        let stocks_before = stocks.clone();
        let orders_before = orders.clone();

        let findings = check_stock(Shop::Closet, &stocks, &orders);

        assert_eq!(stocks, stocks_before);
        assert_eq!(orders, orders_before);
        assert_eq!(
            findings,
            vec![
                finding(Source::Stock, 1, Reason::DuplicateSku),
                finding(Source::Stock, 2, Reason::MissingPhoto),
                finding(Source::Order, 0, Reason::AmbiguousStock),
                finding(Source::Order, 1, Reason::ZeroOrder),
                finding(Source::Order, 2, Reason::CrossShop),
            ]
        );
    }
}