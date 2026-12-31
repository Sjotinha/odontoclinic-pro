//! Normalização de texto para buscas e comparações de nomes dos cadastros.
//!
//! O `lower()`/`LIKE` do SQLite só dobra letras ASCII e não remove acentos;
//! estas funções permitem que "agata" encontre "Ágata" e que "Convenio" e
//! "Convênio" sejam tratados como o mesmo nome.

/// Converte para minúsculas (Unicode) e remove os acentos das letras latinas mais comuns.
pub fn fold_search_text(input: &str) -> String {
    input
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ý' | 'ÿ' => 'y',
            _ => c,
        })
        .collect()
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `true` quando dois nomes são iguais ignorando maiúsculas/minúsculas, acentos
/// e espaços extras (início, fim ou repetidos no meio).
pub fn names_equivalent(a: &str, b: &str) -> bool {
    fold_search_text(&collapse_whitespace(a)) == fold_search_text(&collapse_whitespace(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_remove_acentos_e_dobra_maiusculas() {
        assert_eq!(fold_search_text("Ágata ÁLVARES"), "agata alvares");
        assert_eq!(fold_search_text("João Pedro"), "joao pedro");
        assert_eq!(fold_search_text("Estética"), "estetica");
        assert_eq!(fold_search_text("ÇEDILHA ñ"), "cedilha n");
        assert_eq!(fold_search_text(""), "");
    }

    #[test]
    fn nomes_equivalentes_ignoram_caixa_e_acentos() {
        assert!(names_equivalent("Convênio Sorriso", "convenio sorriso"));
        assert!(names_equivalent("  PARTICULAR ", "particular"));
        assert!(names_equivalent("Estética", "ESTETICA"));
        assert!(names_equivalent("Ágata   Álvares\tPereira", "agata alvares pereira"));
        assert!(!names_equivalent("Convênio Sorriso", "Convênio Sorriso 2"));
        assert!(!names_equivalent("Particular", ""));
    }
}
