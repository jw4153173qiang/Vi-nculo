/* Decimal exato de ponto fixo com escala 10^4. */
#include "vinculo.h"

#include <stdlib.h>
#include <string.h>

typedef unsigned __int128 u128;

static int u128_para_texto(u128 v, char *saida, size_t tamanho) {
    char tmp[64];
    int n = 0;
    if (v == 0) {
        tmp[n++] = '0';
    } else {
        while (v > 0 && n < (int)sizeof(tmp)) {
            tmp[n++] = (char)('0' + (int)(v % 10));
            v /= 10;
        }
    }
    if ((size_t)n + 1 > tamanho) return 0;
    for (int i = 0; i < n; i++) saida[i] = tmp[n - 1 - i];
    saida[n] = '\0';
    return n;
}

int decimal_parse(const char *texto, Decimal *saida) {
    if (!texto) return 0;
    const char *p = texto;
    while (*p == ' ' || *p == '\t' || *p == '\n' || *p == '\r') p++;
    int negativo = 0;
    if (*p == '-') {
        negativo = 1;
        p++;
    } else if (*p == '+') {
        p++;
    }
    const char *inicio = p;
    int tem_virgula = 0;
    int casas = 0;
    int digitos = 0;
    u128 inteiro = 0;
    u128 fracao = 0;
    int viu_separador = 0;
    for (; *p; p++) {
        char c = *p;
        if (c >= '0' && c <= '9') {
            digitos++;
            if (viu_separador) {
                if (casas >= 4) return 0;
                fracao = fracao * 10 + (u128)(c - '0');
                casas++;
            } else {
                if (inteiro > ((u128)-1) / 10) return 0;
                inteiro = inteiro * 10 + (u128)(c - '0');
            }
        } else if ((c == ',' || c == '.') && !viu_separador) {
            viu_separador = 1;
            tem_virgula = 1;
        } else if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
            while (*p == ' ' || *p == '\t' || *p == '\n' || *p == '\r') p++;
            if (*p) return 0;
            break;
        } else {
            return 0;
        }
    }
    (void)tem_virgula;
    (void)inicio;
    if (!digitos) return 0;
    for (int i = casas; i < 4; i++) fracao *= 10;
    u128 total = inteiro * (u128)ESCALA_DECIMAL + fracao;
    if (total > (u128)(((Decimal)-1))) return 0;
    Decimal d = (Decimal)total;
    *saida = negativo ? -d : d;
    return 1;
}

char *decimal_formatar(Decimal d) {
    int negativo = d < 0;
    u128 abs = negativo ? (u128)(-(d + 1)) + 1 : (u128)d;
    u128 inteiro = abs / (u128)ESCALA_DECIMAL;
    u128 fracao = abs % (u128)ESCALA_DECIMAL;
    char parte_inteira[64];
    u128_para_texto(inteiro, parte_inteira, sizeof(parte_inteira));
    Buf b;
    buf_iniciar(&b);
    if (negativo) buf_adicionar_char(&b, '-');
    buf_adicionar(&b, parte_inteira);
    if (fracao != 0) {
        char f[8];
        snprintf(f, sizeof(f), "%04llu", (unsigned long long)fracao);
        int n = 4;
        while (n > 0 && f[n - 1] == '0') n--;
        f[n] = '\0';
        buf_adicionar_char(&b, ',');
        buf_adicionar(&b, f);
    }
    return buf_terminar(&b);
}

int decimal_somar(Decimal a, Decimal b, Decimal *r) {
    Decimal s;
    if (__builtin_add_overflow(a, b, &s)) return 0;
    *r = s;
    return 1;
}

int decimal_subtrair(Decimal a, Decimal b, Decimal *r) {
    Decimal s;
    if (__builtin_sub_overflow(a, b, &s)) return 0;
    *r = s;
    return 1;
}

int decimal_multiplicar(Decimal a, Decimal b, Decimal *r) {
    Decimal bruto;
    if (__builtin_mul_overflow(a, b, &bruto)) return 0;
    Decimal denominador = (Decimal)ESCALA_DECIMAL;
    int negativo = bruto < 0;
    Decimal abs = negativo ? -bruto : bruto;
    Decimal q = (abs + denominador / 2) / denominador;
    *r = negativo ? -q : q;
    return 1;
}

int decimal_dividir(Decimal a, Decimal b, Decimal *r) {
    if (b == 0) return 0;
    Decimal numerador;
    if (__builtin_mul_overflow(a, (Decimal)ESCALA_DECIMAL, &numerador)) return 0;
    *r = numerador / b;
    return 1;
}

Decimal decimal_arredondar(Decimal d, int casas) {
    if (casas >= 4 || casas < 0) return d;
    Decimal fator = 1;
    for (int i = 0; i < 4 - casas; i++) fator *= 10;
    Decimal metade = fator / 2;
    int negativo = d < 0;
    Decimal abs = negativo ? -d : d;
    Decimal q = (abs + metade) / fator;
    q *= fator;
    return negativo ? -q : q;
}
