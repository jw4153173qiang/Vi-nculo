/* Valores, formatação e comparação. */
#include "vinculo.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

static Valor *valor_novo(ValorTipo tipo) {
    Valor *v = v_calloc(1, sizeof(Valor));
    v->tipo = tipo;
    return v;
}

Valor *valor_novo_inteiro(int64_t v) {
    Valor *r = valor_novo(V_INTEIRO);
    r->u.inteiro = v;
    return r;
}

Valor *valor_novo_decimal(Decimal d) {
    Valor *r = valor_novo(V_DECIMAL);
    r->u.decimal = d;
    return r;
}

Valor *valor_novo_real(double v) {
    Valor *r = valor_novo(V_REAL);
    r->u.real = v;
    return r;
}

Valor *valor_novo_texto(const char *s) {
    Valor *r = valor_novo(V_TEXTO);
    r->u.texto = v_strdup(s ? s : "");
    return r;
}

Valor *valor_novo_caractere(const char *utf8) {
    Valor *r = valor_novo(V_CARACTERE);
    r->u.texto = v_strdup(utf8 ? utf8 : "");
    return r;
}

Valor *valor_novo_logico(int v) {
    Valor *r = valor_novo(V_LOGICO);
    r->u.logico = v ? 1 : 0;
    return r;
}

Valor *valor_novo_nulo(void) {
    return valor_novo(V_NULO);
}

Valor *valor_novo_lista(Valor **itens, int n, int eh_tupla) {
    Valor *r = valor_novo(eh_tupla ? V_TUPLA : V_LISTA);
    r->u.lista.itens = itens;
    r->u.lista.n = n;
    return r;
}

Valor *valor_novo_mapa(void) {
    return valor_novo(V_MAPA);
}

Valor *valor_novo_registro(void) {
    return valor_novo(V_REGISTRO);
}

Valor *valor_novo_resolucao(struct Relatorio *r) {
    Valor *v = valor_novo(V_RESOLUCAO);
    v->u.resolucao = r;
    return v;
}

void valor_mapa_definir(Valor *mapa, const char *chave, Valor *v) {
    if (!mapa || (mapa->tipo != V_MAPA && mapa->tipo != V_REGISTRO)) return;
    for (int i = 0; i < mapa->u.mapa.n; i++) {
        if (strcmp(mapa->u.mapa.itens[i].chave, chave) == 0) {
            mapa->u.mapa.itens[i].valor = v;
            return;
        }
    }
    if (mapa->u.mapa.n == mapa->u.mapa.capacidade) {
        mapa->u.mapa.capacidade = mapa->u.mapa.capacidade ? mapa->u.mapa.capacidade * 2 : 4;
        mapa->u.mapa.itens = v_realloc(mapa->u.mapa.itens,
                                      sizeof(ParValor) * (size_t)mapa->u.mapa.capacidade);
    }
    /* Inserção ordenada por chave, como um mapa ordenado. */
    int pos = mapa->u.mapa.n;
    for (int i = 0; i < mapa->u.mapa.n; i++) {
        if (strcmp(mapa->u.mapa.itens[i].chave, chave) > 0) {
            pos = i;
            break;
        }
    }
    for (int i = mapa->u.mapa.n; i > pos; i--) mapa->u.mapa.itens[i] = mapa->u.mapa.itens[i - 1];
    mapa->u.mapa.itens[pos].chave = v_strdup(chave);
    mapa->u.mapa.itens[pos].valor = v;
    mapa->u.mapa.n++;
}

Valor *valor_mapa_obter(Valor *mapa, const char *chave) {
    if (!mapa || (mapa->tipo != V_MAPA && mapa->tipo != V_REGISTRO)) return NULL;
    for (int i = 0; i < mapa->u.mapa.n; i++) {
        if (strcmp(mapa->u.mapa.itens[i].chave, chave) == 0) return mapa->u.mapa.itens[i].valor;
    }
    return NULL;
}

const char *valor_tipo_nome(const Valor *v) {
    if (!v) return "Nulo";
    switch (v->tipo) {
        case V_INTEIRO: return "Inteiro";
        case V_DECIMAL: return "Decimal";
        case V_REAL: return "Real";
        case V_TEXTO: return "Texto";
        case V_CARACTERE: return "Caractere";
        case V_LOGICO: return "Lógico";
        case V_LISTA: return "Lista";
        case V_TUPLA: return "Tupla";
        case V_MAPA: return "Mapa";
        case V_REGISTRO: return "Registro";
        case V_RESOLUCAO: return "Resultado";
        case V_NULO: return "Nulo";
    }
    return "Nulo";
}

static void exibir_recursivo(const Valor *v, Buf *b) {
    if (!v) {
        buf_adicionar(b, "nulo");
        return;
    }
    switch (v->tipo) {
        case V_INTEIRO:
            buf_printf(b, "%lld", (long long)v->u.inteiro);
            break;
        case V_DECIMAL: {
            char *s = decimal_formatar(v->u.decimal);
            buf_adicionar(b, s);
            break;
        }
        case V_REAL: {
            char tmp[64];
            snprintf(tmp, sizeof(tmp), "%.15g", v->u.real);
            buf_adicionar(b, tmp);
            break;
        }
        case V_TEXTO:
        case V_CARACTERE:
            buf_adicionar(b, v->u.texto ? v->u.texto : "");
            break;
        case V_LOGICO:
            buf_adicionar(b, v->u.logico ? "verdadeiro" : "falso");
            break;
        case V_LISTA:
            buf_adicionar_char(b, '[');
            for (int i = 0; i < v->u.lista.n; i++) {
                if (i) buf_adicionar(b, ", ");
                exibir_recursivo(v->u.lista.itens[i], b);
            }
            buf_adicionar_char(b, ']');
            break;
        case V_TUPLA:
            buf_adicionar(b, "⟨");
            for (int i = 0; i < v->u.lista.n; i++) {
                if (i) buf_adicionar(b, "; ");
                exibir_recursivo(v->u.lista.itens[i], b);
            }
            buf_adicionar(b, "⟩");
            break;
        case V_MAPA:
            buf_adicionar_char(b, '{');
            for (int i = 0; i < v->u.mapa.n; i++) {
                if (i) buf_adicionar(b, ", ");
                buf_adicionar(b, v->u.mapa.itens[i].chave);
                buf_adicionar(b, ": ");
                exibir_recursivo(v->u.mapa.itens[i].valor, b);
            }
            buf_adicionar_char(b, '}');
            break;
        case V_REGISTRO:
            buf_adicionar(b, "«");
            for (int i = 0; i < v->u.mapa.n; i++) {
                if (i) buf_adicionar(b, "; ");
                buf_adicionar(b, v->u.mapa.itens[i].chave);
                buf_adicionar(b, ": ");
                exibir_recursivo(v->u.mapa.itens[i].valor, b);
            }
            buf_adicionar(b, "»");
            break;
        case V_RESOLUCAO: {
            char *s = relatorio_resumo((Relatorio *)v->u.resolucao);
            buf_adicionar(b, s);
            break;
        }
        case V_NULO:
            buf_adicionar(b, "nulo");
            break;
    }
}

char *valor_exibir(const Valor *v) {
    Buf b;
    buf_iniciar(&b);
    exibir_recursivo(v, &b);
    return buf_terminar(&b);
}

static void escapar_json(const char *s, Buf *b) {
    for (const unsigned char *p = (const unsigned char *)s; *p; p++) {
        switch (*p) {
            case '"': buf_adicionar(b, "\\\""); break;
            case '\\': buf_adicionar(b, "\\\\"); break;
            case '\n': buf_adicionar(b, "\\n"); break;
            case '\r': buf_adicionar(b, "\\r"); break;
            case '\t': buf_adicionar(b, "\\t"); break;
            default: buf_adicionar_char(b, (char)*p); break;
        }
    }
}

static void json_recursivo(const Valor *v, Buf *b) {
    if (!v) {
        buf_adicionar(b, "null");
        return;
    }
    switch (v->tipo) {
        case V_INTEIRO:
            buf_printf(b, "%lld", (long long)v->u.inteiro);
            break;
        case V_DECIMAL: {
            char *s = decimal_formatar(v->u.decimal);
            for (char *p = s; *p; p++) if (*p == ',') *p = '.';
            buf_adicionar(b, s);
            break;
        }
        case V_REAL: {
            char tmp[64];
            snprintf(tmp, sizeof(tmp), "%.15g", v->u.real);
            buf_adicionar(b, tmp);
            break;
        }
        case V_TEXTO:
        case V_CARACTERE:
            buf_adicionar_char(b, '"');
            escapar_json(v->u.texto ? v->u.texto : "", b);
            buf_adicionar_char(b, '"');
            break;
        case V_LOGICO:
            buf_adicionar(b, v->u.logico ? "true" : "false");
            break;
        case V_LISTA:
        case V_TUPLA:
            buf_adicionar_char(b, '[');
            for (int i = 0; i < v->u.lista.n; i++) {
                if (i) buf_adicionar_char(b, ',');
                json_recursivo(v->u.lista.itens[i], b);
            }
            buf_adicionar_char(b, ']');
            break;
        case V_MAPA:
        case V_REGISTRO:
            buf_adicionar_char(b, '{');
            for (int i = 0; i < v->u.mapa.n; i++) {
                if (i) buf_adicionar_char(b, ',');
                buf_adicionar_char(b, '"');
                escapar_json(v->u.mapa.itens[i].chave, b);
                buf_adicionar_char(b, '"');
                buf_adicionar_char(b, ':');
                json_recursivo(v->u.mapa.itens[i].valor, b);
            }
            buf_adicionar_char(b, '}');
            break;
        case V_RESOLUCAO:
            buf_adicionar(b, "null");
            break;
        case V_NULO:
            buf_adicionar(b, "null");
            break;
    }
}

char *valor_json(const Valor *v) {
    Buf b;
    buf_iniciar(&b);
    json_recursivo(v, &b);
    return buf_terminar(&b);
}

int valor_igual(const Valor *a, const Valor *b) {
    if (!a || !b) return a == b;
    if (a->tipo == V_INTEIRO && b->tipo == V_DECIMAL) {
        Decimal d;
        if (!valor_para_decimal(a, &d)) return 0;
        return d == b->u.decimal;
    }
    if (a->tipo == V_DECIMAL && b->tipo == V_INTEIRO) return valor_igual(b, a);
    if (a->tipo != b->tipo) return 0;
    switch (a->tipo) {
        case V_INTEIRO: return a->u.inteiro == b->u.inteiro;
        case V_DECIMAL: return a->u.decimal == b->u.decimal;
        case V_REAL: return a->u.real == b->u.real;
        case V_TEXTO:
        case V_CARACTERE: return strcmp(a->u.texto, b->u.texto) == 0;
        case V_LOGICO: return a->u.logico == b->u.logico;
        case V_NULO: return 1;
        case V_LISTA:
        case V_TUPLA:
            if (a->u.lista.n != b->u.lista.n) return 0;
            for (int i = 0; i < a->u.lista.n; i++) {
                if (!valor_igual(a->u.lista.itens[i], b->u.lista.itens[i])) return 0;
            }
            return 1;
        case V_MAPA:
        case V_REGISTRO:
            if (a->u.mapa.n != b->u.mapa.n) return 0;
            for (int i = 0; i < a->u.mapa.n; i++) {
                Valor *outro = valor_mapa_obter((Valor *)b, a->u.mapa.itens[i].chave);
                if (!outro || !valor_igual(a->u.mapa.itens[i].valor, outro)) return 0;
            }
            return 1;
        case V_RESOLUCAO: return a->u.resolucao == b->u.resolucao;
    }
    return 0;
}

int valor_para_inteiro(const Valor *v, int64_t *saida) {
    if (!v) return 0;
    if (v->tipo == V_INTEIRO) {
        *saida = v->u.inteiro;
        return 1;
    }
    if (v->tipo == V_DECIMAL) {
        if (v->u.decimal % (Decimal)ESCALA_DECIMAL != 0) return 0;
        *saida = (int64_t)(v->u.decimal / (Decimal)ESCALA_DECIMAL);
        return 1;
    }
    return 0;
}

int valor_para_logico(const Valor *v, int *saida) {
    if (!v || v->tipo != V_LOGICO) return 0;
    *saida = v->u.logico;
    return 1;
}

int valor_para_decimal(const Valor *v, Decimal *saida) {
    if (!v) return 0;
    if (v->tipo == V_DECIMAL) {
        *saida = v->u.decimal;
        return 1;
    }
    if (v->tipo == V_INTEIRO) {
        Decimal r;
        if (__builtin_mul_overflow((Decimal)v->u.inteiro, (Decimal)ESCALA_DECIMAL, &r)) return 0;
        *saida = r;
        return 1;
    }
    return 0;
}

int valor_para_real(const Valor *v, double *saida) {
    if (!v) return 0;
    if (v->tipo == V_REAL) {
        *saida = v->u.real;
        return 1;
    }
    if (v->tipo == V_INTEIRO) {
        *saida = (double)v->u.inteiro;
        return 1;
    }
    if (v->tipo == V_DECIMAL) {
        *saida = (double)v->u.decimal / (double)ESCALA_DECIMAL;
        return 1;
    }
    return 0;
}

int valor_comparar(const Valor *a, const Valor *b, int64_t *resultado) {
    Decimal da, db;
    if (valor_para_decimal(a, &da) && valor_para_decimal(b, &db)) {
        *resultado = da < db ? -1 : da > db ? 1 : 0;
        return 1;
    }
    double ra, rb;
    if (valor_para_real(a, &ra) && valor_para_real(b, &rb)) {
        *resultado = ra < rb ? -1 : ra > rb ? 1 : 0;
        return 1;
    }
    if (a->tipo == V_TEXTO && b->tipo == V_TEXTO) {
        int c = strcmp(a->u.texto, b->u.texto);
        *resultado = c < 0 ? -1 : c > 0 ? 1 : 0;
        return 1;
    }
    if (a->tipo == V_CARACTERE && b->tipo == V_CARACTERE) {
        int c = strcmp(a->u.texto, b->u.texto);
        *resultado = c < 0 ? -1 : c > 0 ? 1 : 0;
        return 1;
    }
    if (a->tipo == V_LOGICO && b->tipo == V_LOGICO) {
        *resultado = (int64_t)a->u.logico - (int64_t)b->u.logico;
        *resultado = *resultado < 0 ? -1 : *resultado > 0 ? 1 : 0;
        return 1;
    }
    return 0;
}

int utf8_contar(const char *texto) {
    if (!texto) return 0;
    int n = 0;
    for (const unsigned char *p = (const unsigned char *)texto; *p; p++) {
        if ((*p & 0xC0) != 0x80) n++;
    }
    return n;
}

int utf8_proximo(const char *texto, size_t *pos, char *saida, size_t tamanho) {
    if (!texto || !pos || *pos >= strlen(texto)) return 0;
    unsigned char c = (unsigned char)texto[*pos];
    size_t passo = 1;
    if ((c & 0xE0) == 0xC0) passo = 2;
    else if ((c & 0xF0) == 0xE0) passo = 3;
    else if ((c & 0xF8) == 0xF0) passo = 4;
    if (*pos + passo > strlen(texto)) passo = 1;
    if (saida && tamanho) {
        size_t copiar = passo < tamanho - 1 ? passo : tamanho - 1;
        memcpy(saida, texto + *pos, copiar);
        saida[copiar] = '\0';
    }
    *pos += passo;
    return 1;
}
