"""Exporta fixtures DEDICADOS de `rapidfuzz.fuzz.token_sort_ratio` (paridade Rust).

Foco: casos de fronteira (scores 78-97, perto do limite de 88.0 usado pelos
enrichers) e casos extremos (vazio, cedilha, trema, tokens repetidos, caixa,
unicode). Gerado SEMPRE chamando a função real do Python — nunca hardcoded.

Uso: python tools/export_token_sort_fixtures.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from rapidfuzz import fuzz  # noqa: E402

GOLDEN_DIR = Path("tests/golden")

# Pares de fronteira: titulos academicos realistas com scores proximos de 88.
BORDERLINE_PAIRS = [
    ("O processo de conhecer em avaliacao psicologica", "O processo de conhecer em avaliacao psicologica"),
    ("O processo de conhecer em avaliacao psicologica", "processo de conhecer em avaliacao psicologica"),
    ("O processo de conhecer em avaliacao psicologica", "O processo do conhecer em avaliacao psicologica"),
    ("Revista Brasileira de Psicologia", "Revista Brasileira de Psicologia"),
    ("Revista Brasileira de Psicologia", "Rev Bras Psicologia"),
    ("Revista Brasileira de Psicologia", "Revista Brasileira de Psicologia Clinica"),
    ("Avaliacao Psicologica Adulto", "Avaliacao Psicologica do Adulto"),
    ("Avaliacao Psicologica Adulto", "Avaliacao Psicologica Adultos"),
    ("Micro Sistemas", "Microsistemas"),
    ("Micro Sistemas", "Micro Sistemas e Informatica"),
    ("Ciencia da Computacao", "Ciencias da Computacao"),
    ("Ciencia da Computacao", "Ciencia da Computacao Aplicada"),
    ("Psicologia Clinica", "Psicologia Clínica"),
    ("Psicologia", "Psicologia Clinica"),
    ("Avaliacao", "Avaliação Psicológica"),
    ("Manual de Psicologia Juridica", "Manual de Psicologia Juridica"),
    ("Manual de Psicologia Juridica", "Manual de Psicologia Judicial"),
    ("Introducao a Psicanalise", "Introducao a Psicanalise"),
    ("Introducao a Psicanalise", "Introducao a Psicanalise Clinica"),
    ("O festim dos corvos", "O festim dos corvos"),
    ("O festim dos corvos", "Festa dos corvos"),
    ("A Arte da Guerra", "A Arte da Guerra"),
    ("A Arte da Guerra", "A Arte da Guerra Sun Tzu"),
    ("Sistema Conselhos de Psicologia", "Sistema Conselhos Regionais de Psicologia"),
    ("Ano da Avaliacao Psicologica", "Ano da Avaliacao Psicologica"),
    ("Ano da Avaliacao Psicologica", "Ano de Avaliacao Psicologica"),
    ("Textos Geradores", "Texto Gerador"),
    ("Brasilia DF", "Brasilia-DF"),
    ("Ficha Catalografica", "Ficha catalografica"),
    ("Dados Internacionais de Catalogacao", "Dados Internacionais de Catalogacao na Publicacao"),
    ("Saude Mental", "Saude mental e trabalho"),
    ("Trabalho e Saude Mental", "Saude Mental e Trabalho"),
]

# Casos extremos: unicode, repeticao, caixa, vazio.
EXTREME_PAIRS = [
    ("", ""),
    ("abc", ""),
    ("café", "cafe"),
    ("coração", "coracao"),
    ("ÃRVORE", "arvore"),
    ("Über", "Uber"),
    ("mae", "mãe"),
    ("avô", "avo"),
    ("psicologia psicologia", "psicologia"),
    ("a a a", "a b c"),
    ("Um Dois Tres Quatro", "Quatro Tres Dois Um"),
    ("aaaaaaaaaa", "aaaaaaaaab"),
    ("x y z", "x y"),
    ("O", "A"),
    ("numero", "número"),
]


def main() -> None:
    fixtures = []
    for a, b in [*BORDERLINE_PAIRS, *EXTREME_PAIRS]:
        fixtures.append(
            {
                "fn": "token_sort_ratio",
                "entrada": {"a": a, "b": b},
                "saida": fuzz.token_sort_ratio(a, b),
            }
        )

    out = GOLDEN_DIR / "token_sort_ratio.json"
    GOLDEN_DIR.mkdir(parents=True, exist_ok=True)
    with open(out, "w", encoding="utf-8") as f:
        json.dump(fixtures, f, ensure_ascii=False, indent=2)

    scores = [fx["saida"] for fx in fixtures]
    near_boundary = sum(1 for s in scores if 78.0 <= s <= 97.0)
    print(f"gerado: {out} ({len(fixtures)} fixtures)")
    print(f"  casos de fronteira (78-97): {near_boundary}")
    print(f"  score min/max: {min(scores):.1f} / {max(scores):.1f}")
    diffs = [abs(fuzz.token_sort_ratio(a, b) - s) for (a, b), s in zip([*BORDERLINE_PAIRS, *EXTREME_PAIRS], scores)]
    print(f"  auto-consistencia (deve ser 0): {max(diffs) if diffs else 'n/a'}")


if __name__ == "__main__":
    main()