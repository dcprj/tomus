// CONTROLE NEGATIVO DO CI: teste rompido de proposicao.
// Objetivo: verificar que o CI Gate reprova quando um teste Rust falha.
// Nao altera teste existente, nao usa ignore nem continue-on-error.
#[test]
fn ci_negativo_falha_propositalmente() {
    assert!(false, "controle negativo: este teste falha de proposicao");
}
