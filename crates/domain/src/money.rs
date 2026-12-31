//! Value objects monetários. Dinheiro é SEMPRE inteiro em centavos (i64);
//! percentuais são SEMPRE inteiros em pontos-base (10000 = 100,00%).
//! Nenhum cálculo usa ponto flutuante.

use odontoclinic_shared::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::Neg;

/// Valor monetário em centavos. Pode ser negativo (estornos/ajustes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Money = Money(0);

    pub const fn from_cents(cents: i64) -> Self {
        Money(cents)
    }

    pub const fn cents(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, other: Money) -> AppResult<Money> {
        self.0
            .checked_add(other.0)
            .map(Money)
            .ok_or_else(|| AppError::validation("Estouro de valor monetário na soma"))
    }

    pub fn checked_sub(self, other: Money) -> AppResult<Money> {
        self.0
            .checked_sub(other.0)
            .map(Money)
            .ok_or_else(|| AppError::validation("Estouro de valor monetário na subtração"))
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Aplica um percentual em pontos-base com arredondamento comercial (meio para longe do zero).
    pub fn apply_bps(self, bps: PercentageBps) -> Money {
        Money(mul_div_round_half_away(self.0 as i128, bps.0 as i128, 10_000))
    }

    /// Multiplica por uma quantidade inteira (ex.: quantidade de itens), com checagem de estouro.
    pub fn checked_mul_int(self, factor: i64) -> AppResult<Money> {
        self.0
            .checked_mul(factor)
            .map(Money)
            .ok_or_else(|| AppError::validation("Estouro de valor monetário na multiplicação"))
    }

    pub fn sum<I: IntoIterator<Item = Money>>(items: I) -> AppResult<Money> {
        let mut total: i64 = 0;
        for m in items {
            total = total
                .checked_add(m.0)
                .ok_or_else(|| AppError::validation("Estouro de valor monetário na soma"))?;
        }
        Ok(Money(total))
    }
}

impl Neg for Money {
    type Output = Money;
    fn neg(self) -> Money {
        Money(-self.0)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", odontoclinic_shared::format::format_brl(self.0))
    }
}

/// Arredondamento meio-para-longe-do-zero de `num / den` (den > 0), 100% inteiro.
pub fn mul_div_round_half_away(num: i128, mul: i128, den: i128) -> i64 {
    debug_assert!(den > 0);
    let product = num * mul;
    let negative = product < 0;
    let abs = product.abs();
    let quotient = abs / den;
    let remainder = abs % den;
    let rounded = if remainder * 2 >= den { quotient + 1 } else { quotient };
    let signed = if negative { -rounded } else { rounded };
    // A faixa i64 é suficiente para os valores do sistema (limite ~92 quatrilhões de reais).
    signed.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Percentual em pontos-base: 10000 = 100,00%; 1000 = 10,00%; 1 = 0,01%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PercentageBps(i64);

impl PercentageBps {
    pub const ZERO: PercentageBps = PercentageBps(0);
    pub const ONE_HUNDRED: PercentageBps = PercentageBps(10_000);

    pub fn new(bps: i64) -> AppResult<Self> {
        if !(0..=10_000).contains(&bps) {
            return Err(AppError::validation("Percentual deve estar entre 0% e 100%"));
        }
        Ok(PercentageBps(bps))
    }

    /// Aceita valores fora da faixa para ajustes internos auditados (ex.: estorno).
    pub const fn from_bps_unchecked(bps: i64) -> Self {
        PercentageBps(bps)
    }

    pub const fn bps(self) -> i64 {
        self.0
    }

    /// Converte texto percentual pt-BR (`10`, `10,5`, `10.25`) em pontos-base, sem float.
    pub fn parse_percent(raw: &str) -> AppResult<Self> {
        let s = raw.trim().replace(['%', ' '], "");
        if s.is_empty() {
            return Err(AppError::validation("Percentual vazio"));
        }
        let normalized = s.replace(',', ".");
        let mut parts = normalized.split('.');
        let int_part = parts.next().unwrap_or("");
        let frac_part = parts.next().unwrap_or("");
        if parts.next().is_some() {
            return Err(AppError::validation("Percentual inválido"));
        }
        if int_part.is_empty() && frac_part.is_empty() {
            return Err(AppError::validation("Percentual inválido"));
        }
        if !int_part.chars().all(|c| c.is_ascii_digit()) || !frac_part.chars().all(|c| c.is_ascii_digit()) {
            return Err(AppError::validation("Percentual inválido"));
        }
        if frac_part.len() > 2 {
            return Err(AppError::validation("Use no máximo duas casas decimais no percentual"));
        }
        let whole: i64 = if int_part.is_empty() { 0 } else { int_part.parse().map_err(|_| AppError::validation("Percentual inválido"))? };
        let frac: i64 = format!("{:0<2}", frac_part).parse().map_err(|_| AppError::validation("Percentual inválido"))?;
        let bps = whole
            .checked_mul(100)
            .and_then(|v| v.checked_add(frac))
            .ok_or_else(|| AppError::validation("Percentual inválido"))?;
        Self::new(bps)
    }

    /// Formata em texto pt-BR: `10,00%`.
    pub fn format_percent(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.abs();
        format!("{}{},{:02}%", sign, abs / 100, abs % 100)
    }

    pub fn apply_to(self, amount: Money) -> Money {
        amount.apply_bps(self)
    }
}

impl fmt::Display for PercentageBps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_percent())
    }
}

/// Tipo de desconto global (espelha o banco).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DiscountKind {
    Fixed,
    Percent,
}

/// Calcula o desconto em centavos a partir do subtotal. `value` é centavos (Fixed)
/// ou pontos-base (Percent). Nunca ultrapassa o subtotal nem fica negativo.
pub fn compute_discount(subtotal: Money, kind: DiscountKind, value: i64) -> AppResult<Money> {
    if subtotal.is_negative() {
        return Err(AppError::validation("Subtotal não pode ser negativo"));
    }
    if value < 0 {
        return Err(AppError::validation("Desconto não pode ser negativo"));
    }
    let discount = match kind {
        DiscountKind::Fixed => Money::from_cents(value),
        DiscountKind::Percent => {
            let bps = PercentageBps::new(value)?;
            subtotal.apply_bps(bps)
        }
    };
    Ok(if discount > subtotal { subtotal } else { discount })
}

/// Divide um total em N parcelas inteiras; a diferença de centavos vai nas primeiras parcelas.
/// Garante que a soma das parcelas seja exatamente o total.
pub fn split_installments(total: Money, count: u32) -> AppResult<Vec<Money>> {
    if count == 0 {
        return Err(AppError::validation("Número de parcelas deve ser ao menos 1"));
    }
    if total.is_negative() {
        return Err(AppError::validation("Total não pode ser negativo"));
    }
    let n = count as i64;
    let base = total.0 / n;
    let remainder = total.0 % n;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..n {
        let extra = if i < remainder { 1 } else { 0 };
        out.push(Money(base + extra));
    }
    Ok(out)
}

/// Distribui um desconto global proporcionalmente entre itens, usando o método do maior resto,
/// garantindo que a soma seja exatamente `discount`. Retorna um vetor de centavos por item.
pub fn allocate_discount_proportionally(item_net_cents: &[i64], discount: Money) -> AppResult<Vec<Money>> {
    if discount.is_negative() {
        return Err(AppError::validation("Desconto não pode ser negativo"));
    }
    let total: i128 = item_net_cents.iter().map(|c| (*c).max(0) as i128).sum();
    if total <= 0 {
        return Ok(vec![Money::ZERO; item_net_cents.len()]);
    }
    let d = discount.0 as i128;
    if d > total {
        return Err(AppError::validation("Desconto maior que a soma dos itens"));
    }
    let mut allocated = Vec::with_capacity(item_net_cents.len());
    let mut remainders: Vec<(usize, i128)> = Vec::with_capacity(item_net_cents.len());
    let mut used: i128 = 0;
    for (idx, cents) in item_net_cents.iter().enumerate() {
        let base = (*cents).max(0) as i128;
        let exact = d * base;
        let floor = exact / total;
        let rem = exact % total;
        allocated.push(floor);
        remainders.push((idx, rem));
        used += floor;
    }
    let mut left = d - used;
    remainders.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (idx, _) in remainders {
        if left == 0 {
            break;
        }
        allocated[idx] += 1;
        left -= 1;
    }
    // Nunca alocar mais do que o próprio item.
    for (idx, cents) in item_net_cents.iter().enumerate() {
        if allocated[idx] > (*cents).max(0) as i128 {
            allocated[idx] = (*cents).max(0) as i128;
        }
    }
    Ok(allocated.into_iter().map(|v| Money(v as i64)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discount_computation() {
        let subtotal = Money::from_cents(10_000);
        assert_eq!(compute_discount(subtotal, DiscountKind::Percent, 1000).unwrap(), Money::from_cents(1_000));
        assert_eq!(compute_discount(subtotal, DiscountKind::Fixed, 2500).unwrap(), Money::from_cents(2_500));
        assert_eq!(compute_discount(subtotal, DiscountKind::Fixed, 999_999).unwrap(), subtotal);
        assert!(compute_discount(subtotal, DiscountKind::Percent, 10_001).is_err());
    }

    #[test]
    fn bps_rounding_is_half_away_from_zero() {
        // 10,005% de 100 centavos = 10,005 centavos -> 10
        assert_eq!(PercentageBps::new(1000).unwrap().apply_to(Money::from_cents(100)), Money::from_cents(10));
        // 50% de 1 centavo = 0,5 -> 1 (meio para longe do zero)
        assert_eq!(PercentageBps::new(5000).unwrap().apply_to(Money::from_cents(1)), Money::from_cents(1));
        // 50% de 3 centavos = 1,5 -> 2
        assert_eq!(PercentageBps::new(5000).unwrap().apply_to(Money::from_cents(3)), Money::from_cents(2));
        // -25% de 10 centavos = -2,5 -> -3
        assert_eq!(PercentageBps::new(2500).unwrap().apply_to(Money::from_cents(-10)), Money::from_cents(-3));
        // 12,5% de 1 centavo = 0,125 -> 0
        assert_eq!(PercentageBps::new(1250).unwrap().apply_to(Money::from_cents(1)), Money::ZERO);
    }

    #[test]
    fn percent_parse_and_format() {
        assert_eq!(PercentageBps::parse_percent("10").unwrap().bps(), 1000);
        assert_eq!(PercentageBps::parse_percent("10,5").unwrap().bps(), 1050);
        assert_eq!(PercentageBps::parse_percent("12.25%").unwrap().bps(), 1225);
        assert_eq!(PercentageBps::parse_percent("100").unwrap().bps(), 10_000);
        assert!(PercentageBps::parse_percent("100,01").is_err());
        assert!(PercentageBps::parse_percent("abc").is_err());
        assert!(PercentageBps::parse_percent("-5").is_err());
        assert_eq!(PercentageBps::new(1050).unwrap().format_percent(), "10,50%");
        assert_eq!(PercentageBps::new(5).unwrap().format_percent(), "0,05%");
    }

    #[test]
    fn installments_keep_total_exact() {
        let parts = split_installments(Money::from_cents(10_000), 3).unwrap();
        assert_eq!(parts.iter().map(|m| m.cents()).collect::<Vec<_>>(), vec![3334, 3333, 3333]);
        assert_eq!(Money::sum(parts).unwrap(), Money::from_cents(10_000));
        let parts = split_installments(Money::from_cents(10), 4).unwrap();
        assert_eq!(parts.iter().map(|m| m.cents()).collect::<Vec<_>>(), vec![3, 3, 2, 2]);
        assert!(split_installments(Money::from_cents(10), 0).is_err());
        assert!(split_installments(Money::from_cents(-1), 2).is_err());
    }

    #[test]
    fn discount_allocation_uses_largest_remainder() {
        // 10,00 de desconto em itens de 33,33 / 33,33 / 33,34 => 3,33 / 3,33 / 3,34
        let alloc = allocate_discount_proportionally(&[3333, 3333, 3334], Money::from_cents(1000)).unwrap();
        let cents: Vec<i64> = alloc.iter().map(|m| m.cents()).collect();
        assert_eq!(cents.iter().sum::<i64>(), 1000);
        assert_eq!(cents, vec![333, 333, 334]);
        // 1 centavo em dois itens iguais => o primeiro recebe
        let alloc = allocate_discount_proportionally(&[100, 100], Money::from_cents(1)).unwrap();
        assert_eq!(alloc.iter().map(|m| m.cents()).collect::<Vec<_>>(), vec![1, 0]);
    }

    #[test]
    fn money_overflow_is_reported() {
        assert!(Money::from_cents(i64::MAX).checked_add(Money::from_cents(1)).is_err());
        assert!(Money::from_cents(i64::MIN).checked_sub(Money::from_cents(1)).is_err());
    }
}
