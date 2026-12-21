"""Gera as pinturas do tema Renascença do app nativo a partir das do app atual (assets/temas/renascenca-*.webp).

O app atual escurece a pintura no CSS (styles-renascenca.css: `filter: sepia(.28) saturate(.92) brightness(.62)
contrast(1.04)`); o iced não tem filtro de imagem, então o verniz já vai pronto na imagem. As quatro etapas viram uma
matriz de cor só, com as fórmulas dos filtros do CSS.

Rodar da pasta do repositório: python nativo/crates/nebula-iced/recursos/renascenca/gerar.py
"""
from pathlib import Path

from PIL import Image

OBRAS = ["atenas", "anunciacao", "ceia", "adao", "venus", "primavera", "jardim"]


def multiplica(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def sepia(q):
    r = 1 - q
    return [
        [0.393 + 0.607 * r, 0.769 - 0.769 * r, 0.189 - 0.189 * r],
        [0.349 - 0.349 * r, 0.686 + 0.314 * r, 0.168 - 0.168 * r],
        [0.272 - 0.272 * r, 0.534 - 0.534 * r, 0.131 + 0.869 * r],
    ]


def satura(s):
    return [
        [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s],
        [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s],
        [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s],
    ]


def brilho(b):
    return [[b, 0, 0], [0, b, 0], [0, 0, b]]


def main():
    raiz = Path(__file__).resolve().parents[5]
    # Na ordem do CSS: primeiro o sépia, por último o contraste
    m = multiplica(brilho(0.62), multiplica(satura(0.92), sepia(0.28)))
    contraste = 1.04
    matriz = []
    for linha in m:
        matriz += [contraste * v for v in linha] + [(0.5 - 0.5 * contraste) * 255]
    for obra in OBRAS:
        origem = raiz / "assets" / "temas" / f"renascenca-{obra}.webp"
        destino = Path(__file__).parent / f"{obra}.webp"
        Image.open(origem).convert("RGB").convert("RGB", tuple(matriz)).save(destino, "WEBP", quality=72, method=6)
        print(destino.name, destino.stat().st_size)


if __name__ == "__main__":
    main()
