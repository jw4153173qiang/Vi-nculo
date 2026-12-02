/* Análise léxica do Vínculo. */
#include "vinculo.h"

#include <ctype.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    const char *fonte;
    const char *nome;
    size_t n;
    size_t pos;
    int linha;
    int coluna;
    Token *tokens;
    int ntokens;
    int capacidade;
} Lexer;

static void lexer_avancar(Lexer *l) {
    if (l->pos >= l->n) return;
    unsigned char c = (unsigned char)l->fonte[l->pos];
    size_t passo = 1;
    if (c < 0x80) {
        passo = 1;
    } else if ((c & 0xE0) == 0xC0) {
        passo = 2;
    } else if ((c & 0xF0) == 0xE0) {
        passo = 3;
    } else if ((c & 0xF8) == 0xF0) {
        passo = 4;
    }
    if (l->pos + passo > l->n) passo = 1;
    if (l->fonte[l->pos] == '\n') {
        l->linha++;
        l->coluna = 1;
    } else {
        l->coluna++;
    }
    l->pos += passo;
}

static void lexer_avancar_ascii(Lexer *l) {
    if (l->pos >= l->n) return;
    if (l->fonte[l->pos] == '\n') {
        l->linha++;
        l->coluna = 1;
    } else {
        l->coluna++;
    }
    l->pos++;
}

static int decodificar_utf8(const char *s, size_t n, size_t pos, unsigned *cp, size_t *passo) {
    if (pos >= n) return 0;
    unsigned char c = (unsigned char)s[pos];
    if (c < 0x80) {
        *cp = c;
        *passo = 1;
        return 1;
    }
    if ((c & 0xE0) == 0xC0 && pos + 1 < n) {
        *cp = ((unsigned)(c & 0x1F) << 6) | ((unsigned char)s[pos + 1] & 0x3F);
        *passo = 2;
        return 1;
    }
    if ((c & 0xF0) == 0xE0 && pos + 2 < n) {
        *cp = ((unsigned)(c & 0x0F) << 12) | (((unsigned char)s[pos + 1] & 0x3F) << 6) |
              ((unsigned char)s[pos + 2] & 0x3F);
        *passo = 3;
        return 1;
    }
    if ((c & 0xF8) == 0xF0 && pos + 3 < n) {
        *cp = ((unsigned)(c & 0x07) << 18) | (((unsigned char)s[pos + 1] & 0x3F) << 12) |
              (((unsigned char)s[pos + 2] & 0x3F) << 6) | ((unsigned char)s[pos + 3] & 0x3F);
        *passo = 4;
        return 1;
    }
    *cp = c;
    *passo = 1;
    return 1;
}

static int codigo_letra(unsigned cp) {
    if (cp >= 0x00C0 && cp <= 0x00FF && cp != 0x00D7 && cp != 0x00F7) return 1;
    if (cp >= 0x0100 && cp <= 0x024F) return 1;
    if (cp >= 0x0300 && cp <= 0x036F) return 1;
    if (cp >= 0x0400 && cp <= 0x04FF) return 1;
    if (cp >= 0x1E00 && cp <= 0x1EFF) return 1;
    return 0;
}

static int eh_inicio_ident(unsigned char c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
}

static int inicio_ident_em(const char *s, size_t n, size_t pos) {
    if (pos >= n) return 0;
    unsigned char c = (unsigned char)s[pos];
    if (eh_inicio_ident(c)) return 1;
    if (c < 0x80) return 0;
    unsigned cp;
    size_t passo;
    if (!decodificar_utf8(s, n, pos, &cp, &passo)) return 0;
    return codigo_letra(cp);
}

static void lexer_adicionar(Lexer *l, Token t) {
    if (l->ntokens == l->capacidade) {
        l->capacidade = l->capacidade ? l->capacidade * 2 : 128;
        l->tokens = v_realloc(l->tokens, sizeof(Token) * (size_t)l->capacidade);
    }
    l->tokens[l->ntokens++] = t;
}

static void pular_ate_fim_da_linha(Lexer *l) {
    while (l->pos < l->n) {
        char c = l->fonte[l->pos];
        lexer_avancar_ascii(l);
        if (c == '\n') break;
    }
}

static void pular_espacos(Lexer *l) {
    for (;;) {
        while (l->pos < l->n && (l->fonte[l->pos] == ' ' || l->fonte[l->pos] == '\t' ||
                                 l->fonte[l->pos] == '\r' || l->fonte[l->pos] == '\n')) {
            lexer_avancar_ascii(l);
        }
        if (l->pos < l->n && l->fonte[l->pos] == '#') {
            pular_ate_fim_da_linha(l);
            continue;
        }
        if (l->pos + 1 < l->n && l->fonte[l->pos] == '/' && l->fonte[l->pos + 1] == '/') {
            pular_ate_fim_da_linha(l);
            continue;
        }
        break;
    }
}

static Token token_novo(TokenTipo tipo, int linha, int coluna) {
    Token t;
    memset(&t, 0, sizeof(t));
    t.tipo = tipo;
    t.linha = linha;
    t.coluna = coluna;
    return t;
}

static int lexer_erro(Lexer *l, Erro *erro, const char *codigo, const char *mensagem,
                      int linha, int coluna) {
    Trecho t;
    t.inicio.linha = linha;
    t.inicio.coluna = coluna;
    t.inicio.deslocamento = l->pos;
    t.fim = t.inicio;
    erro_definir(erro, codigo, mensagem, t);
    return 0;
}

const char *token_descrever(const Token *t) {
    if (!t) return "fim do arquivo";
    switch (t->tipo) {
        case TOK_IDENT: return v_formatar("identificador «%s»", t->texto ? t->texto : "");
        case TOK_INTEIRO: return v_formatar("inteiro %lld", (long long)t->inteiro);
        case TOK_DECIMAL: return v_formatar("decimal %s", decimal_formatar(t->decimal));
        case TOK_TEXTO: return "texto";
        case TOK_BLOCO: return "bloco";
        case TOK_SEPARADOR: return "«.» ou «;»";
        case TOK_PONTO: return "«.»";
        case TOK_VIRGULA: return "«,»";
        case TOK_DOIS_PONTOS: return "«:»";
        case TOK_ATRIBUICAO: return "«:=»";
        case TOK_IGUALDADE: return "«≡»";
        case TOK_SETA: return "«←»";
        case TOK_ABRE_ANGULAR: return "«⟨»";
        case TOK_FECHA_ANGULAR: return "«⟩»";
        case TOK_ABRE_PARENTESE: return "«(»";
        case TOK_FECHA_PARENTESE: return "«)»";
        case TOK_ABRE_COLCHETE: return "«[»";
        case TOK_FECHA_COLCHETE: return "«]»";
        case TOK_ABRE_CHAVE: return "«{»";
        case TOK_FECHA_CHAVE: return "«}»";
        case TOK_MAIS: return "«+»";
        case TOK_MENOS: return "«−»";
        case TOK_VEZES: return "«×»";
        case TOK_DIVIDIR: return "«÷»";
        case TOK_RESTO: return "«%»";
        case TOK_POTENCIA: return "«^»";
        case TOK_MAIOR: return "«>»";
        case TOK_MENOR: return "«<»";
        case TOK_MAIOR_IGUAL: return "«≥»";
        case TOK_MENOR_IGUAL: return "«≤»";
        case TOK_DIFERENTE: return "«≠»";
        case TOK_INTERROGACAO: return "«?»";
        case TOK_FIM: return "fim do arquivo";
    }
    return "token";
}

static int ler_numero(Lexer *l, Token *saida, Erro *erro, int linha, int coluna) {
    size_t inicio = l->pos;
    while (l->pos < l->n && isdigit((unsigned char)l->fonte[l->pos])) lexer_avancar_ascii(l);
    int tem_decimal = 0;
    if (l->pos + 1 < l->n && l->fonte[l->pos] == ',' &&
        isdigit((unsigned char)l->fonte[l->pos + 1])) {
        tem_decimal = 1;
        lexer_avancar_ascii(l);
        while (l->pos < l->n && isdigit((unsigned char)l->fonte[l->pos])) lexer_avancar_ascii(l);
    }
    char *texto = v_strndup(l->fonte + inicio, l->pos - inicio);
    if (tem_decimal) {
        Decimal d;
        if (!decimal_parse(texto, &d)) {
            free(texto);
            return lexer_erro(l, erro, "VIN003", "decimal inválido", linha, coluna);
        }
        *saida = token_novo(TOK_DECIMAL, linha, coluna);
        saida->decimal = d;
    } else {
        errno = 0;
        char *fim = NULL;
        long long v = strtoll(texto, &fim, 10);
        if (errno == ERANGE || !fim || *fim != '\0') {
            free(texto);
            return lexer_erro(l, erro, "VIN004", "inteiro fora do intervalo de 64 bits",
                              linha, coluna);
        }
        *saida = token_novo(TOK_INTEIRO, linha, coluna);
        saida->inteiro = (int64_t)v;
    }
    free(texto);
    return 1;
}

static int ler_texto_ou_bloco(Lexer *l, Token *saida, Erro *erro, int linha, int coluna) {
    Buf b;
    buf_iniciar(&b);
    int profundidade = 0;
    int tem_quebra = 0;
    lexer_avancar(l); /* consome « */
    while (l->pos < l->n) {
        unsigned char c = (unsigned char)l->fonte[l->pos];
        int proximo_abre = c == 0xC2 && l->pos + 1 < l->n &&
                           (unsigned char)l->fonte[l->pos + 1] == 0xAB;
        int proximo_fecha = c == 0xC2 && l->pos + 1 < l->n &&
                            (unsigned char)l->fonte[l->pos + 1] == 0xBB;
        if (proximo_abre) {
            profundidade++;
            buf_adicionar_n(&b, l->fonte + l->pos, 2);
            lexer_avancar_ascii(l);
            lexer_avancar_ascii(l);
            continue;
        }
        if (proximo_fecha) {
            if (profundidade > 0) {
                profundidade--;
                buf_adicionar_n(&b, l->fonte + l->pos, 2);
                lexer_avancar_ascii(l);
                lexer_avancar_ascii(l);
                continue;
            }
            lexer_avancar_ascii(l);
            lexer_avancar_ascii(l);
            *saida = token_novo(tem_quebra ? TOK_BLOCO : TOK_TEXTO, linha, coluna);
            saida->texto = buf_terminar(&b);
            return 1;
        }
        if (c == '\\') {
            lexer_avancar(l);
            if (l->pos < l->n) {
                char p = l->fonte[l->pos];
                lexer_avancar(l);
                switch ((unsigned char)p) {
                    case 'n': buf_adicionar_char(&b, '\n'); break;
                    case 't': buf_adicionar_char(&b, '\t'); break;
                    case 0xBB: buf_adicionar(&b, "»"); break;
                    case 0xAB: buf_adicionar(&b, "«"); break;
                    case '\\': buf_adicionar_char(&b, '\\'); break;
                    default: buf_adicionar_char(&b, p); break;
                }
            }
            continue;
        }
        if (c == '\n') tem_quebra = 1;
        size_t passo = 1;
        if (c >= 0x80) {
            if ((c & 0xE0) == 0xC0) passo = 2;
            else if ((c & 0xF0) == 0xE0) passo = 3;
            else if ((c & 0xF8) == 0xF0) passo = 4;
            if (l->pos + passo > l->n) passo = 1;
        }
        buf_adicionar_n(&b, l->fonte + l->pos, passo);
        for (size_t i = 0; i < passo; i++) lexer_avancar_ascii(l);
    }
    buf_liberar(&b);
    return lexer_erro(l, erro, "VIN005", "texto ou bloco não fechado com «»", linha, coluna);
}

static int ler_texto_ascii(Lexer *l, Token *saida, Erro *erro, int linha, int coluna) {
    Buf b;
    buf_iniciar(&b);
    lexer_avancar(l);
    while (l->pos < l->n) {
        char c = l->fonte[l->pos];
        if (c == '"') {
            lexer_avancar(l);
            *saida = token_novo(TOK_TEXTO, linha, coluna);
            saida->texto = buf_terminar(&b);
            return 1;
        }
        if (c == '\\') {
            lexer_avancar(l);
            if (l->pos < l->n) {
                char p = l->fonte[l->pos];
                lexer_avancar(l);
                switch (p) {
                    case 'n': buf_adicionar_char(&b, '\n'); break;
                    case 't': buf_adicionar_char(&b, '\t'); break;
                    case '"': buf_adicionar_char(&b, '"'); break;
                    case '\\': buf_adicionar_char(&b, '\\'); break;
                    default: buf_adicionar_char(&b, p); break;
                }
            }
            continue;
        }
        buf_adicionar_char(&b, c);
        lexer_avancar(l);
    }
    buf_liberar(&b);
    return lexer_erro(l, erro, "VIN005", "texto não fechado", linha, coluna);
}

int lexar(const char *fonte, const char *nome, Token **saida, int *n, Erro *erro) {
    Lexer l;
    memset(&l, 0, sizeof(l));
    l.fonte = fonte;
    l.nome = nome;
    l.n = strlen(fonte);
    l.linha = 1;
    l.coluna = 1;
    /* Ignora uma marca de ordem de bytes UTF-8 no início do arquivo. */
    if (l.n >= 3 && (unsigned char)fonte[0] == 0xEF &&
        (unsigned char)fonte[1] == 0xBB && (unsigned char)fonte[2] == 0xBF) {
        l.pos = 3;
    }

    while (1) {
        pular_espacos(&l);
        if (l.pos >= l.n) {
            lexer_adicionar(&l, token_novo(TOK_FIM, l.linha, l.coluna));
            break;
        }
        int linha = l.linha;
        int coluna = l.coluna;
        unsigned char c = (unsigned char)l.fonte[l.pos];
        Token t = token_novo(TOK_FIM, linha, coluna);
        if (c == '.') {
            lexer_avancar_ascii(&l);
            t.tipo = inicio_ident_em(l.fonte, l.n, l.pos) ? TOK_PONTO : TOK_SEPARADOR;
        } else if (c == ';') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_SEPARADOR;
        } else if (c == ',') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_VIRGULA;
        } else if (c == ':') {
            lexer_avancar_ascii(&l);
            if (l.pos < l.n && l.fonte[l.pos] == '=') {
                lexer_avancar_ascii(&l);
                t.tipo = TOK_ATRIBUICAO;
            } else {
                t.tipo = TOK_DOIS_PONTOS;
            }
        } else if (c == 0xE2 && l.pos + 2 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0x89 &&
                   (unsigned char)l.fonte[l.pos + 2] == 0xA1) {
            /* ≡ */
            for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_IGUALDADE;
        } else if (c == '=') {
            lexer_avancar_ascii(&l);
            if (l.pos < l.n && l.fonte[l.pos] == '=') lexer_avancar_ascii(&l);
            t.tipo = TOK_IGUALDADE;
        } else if (c == 0xE2 && l.pos + 2 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0x86 &&
                   (unsigned char)l.fonte[l.pos + 2] == 0x90) {
            /* ← */
            for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_SETA;
        } else if (c == '<') {
            lexer_avancar_ascii(&l);
            if (l.pos < l.n && l.fonte[l.pos] == '-') {
                lexer_avancar_ascii(&l);
                t.tipo = TOK_SETA;
            } else if (l.pos < l.n && l.fonte[l.pos] == '=') {
                lexer_avancar_ascii(&l);
                t.tipo = TOK_MENOR_IGUAL;
            } else {
                t.tipo = TOK_MENOR;
            }
        } else if (c == 0xE2 && l.pos + 2 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0x9F &&
                   (unsigned char)l.fonte[l.pos + 2] == 0xA8) {
            /* ⟨ */
            for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_ABRE_ANGULAR;
        } else if (c == 0xE2 && l.pos + 2 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0x9F &&
                   (unsigned char)l.fonte[l.pos + 2] == 0xA9) {
            /* ⟩ */
            for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_FECHA_ANGULAR;
        } else if (c == '(') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_ABRE_PARENTESE;
        } else if (c == ')') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_FECHA_PARENTESE;
        } else if (c == '[') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_ABRE_COLCHETE;
        } else if (c == ']') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_FECHA_COLCHETE;
        } else if (c == '{') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_ABRE_CHAVE;
        } else if (c == '}') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_FECHA_CHAVE;
        } else if (c == '+') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_MAIS;
        } else if (c == '-' || (c == 0xE2 && l.pos + 2 < l.n &&
                                (unsigned char)l.fonte[l.pos + 1] == 0x88 &&
                                (unsigned char)l.fonte[l.pos + 2] == 0x92)) {
            if (c == '-') lexer_avancar_ascii(&l);
            else for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_MENOS;
        } else if (c == '*' || (c == 0xC3 && l.pos + 1 < l.n &&
                                (unsigned char)l.fonte[l.pos + 1] == 0x97)) {
            if (c == '*') lexer_avancar_ascii(&l);
            else for (int i = 0; i < 2; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_VEZES;
        } else if (c == '/') {
            lexer_avancar_ascii(&l);
            if (l.pos < l.n && l.fonte[l.pos] == '/') {
                pular_ate_fim_da_linha(&l);
                continue;
            }
            t.tipo = TOK_DIVIDIR;
        } else if (c == 0xC3 && l.pos + 1 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0xB7) {
            /* ÷ */
            for (int i = 0; i < 2; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_DIVIDIR;
        } else if (c == '%') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_RESTO;
        } else if (c == '^') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_POTENCIA;
        } else if (c == '>') {
            lexer_avancar_ascii(&l);
            if (l.pos < l.n && l.fonte[l.pos] == '=') {
                lexer_avancar_ascii(&l);
                t.tipo = TOK_MAIOR_IGUAL;
            } else {
                t.tipo = TOK_MAIOR;
            }
        } else if (c == 0xE2 && l.pos + 2 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0x89 &&
                   (unsigned char)l.fonte[l.pos + 2] == 0xA4) {
            /* ≤ */
            for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_MENOR_IGUAL;
        } else if (c == 0xE2 && l.pos + 2 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0x89 &&
                   (unsigned char)l.fonte[l.pos + 2] == 0xA5) {
            /* ≥ */
            for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_MAIOR_IGUAL;
        } else if (c == 0xE2 && l.pos + 2 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0x89 &&
                   (unsigned char)l.fonte[l.pos + 2] == 0xA0) {
            /* ≠ */
            for (int i = 0; i < 3; i++) lexer_avancar_ascii(&l);
            t.tipo = TOK_DIFERENTE;
        } else if (c == '!') {
            lexer_avancar_ascii(&l);
            if (l.pos < l.n && l.fonte[l.pos] == '=') {
                lexer_avancar_ascii(&l);
                t.tipo = TOK_DIFERENTE;
            } else {
                return lexer_erro(&l, erro, "VIN001", "«!» só é válido em «!=»", linha, coluna);
            }
        } else if (c == '?') {
            lexer_avancar_ascii(&l);
            t.tipo = TOK_INTERROGACAO;
        } else if (c == 0xC2 && l.pos + 1 < l.n &&
                   (unsigned char)l.fonte[l.pos + 1] == 0xAB) {
            Token txt;
            if (!ler_texto_ou_bloco(&l, &txt, erro, linha, coluna)) return 0;
            t = txt;
        } else if (c == '"') {
            Token txt;
            if (!ler_texto_ascii(&l, &txt, erro, linha, coluna)) return 0;
            t = txt;
        } else if (isdigit(c)) {
            Token num;
            if (!ler_numero(&l, &num, erro, linha, coluna)) return 0;
            t = num;
        } else if (inicio_ident_em(l.fonte, l.n, l.pos)) {
            size_t inicio = l.pos;
            while (l.pos < l.n) {
                unsigned char b = (unsigned char)l.fonte[l.pos];
                if (b < 0x80) {
                    if (!(isalnum(b) || b == '_')) break;
                    lexer_avancar_ascii(&l);
                    continue;
                }
                unsigned cp;
                size_t passo;
                if (!decodificar_utf8(l.fonte, l.n, l.pos, &cp, &passo)) break;
                if (!codigo_letra(cp)) break;
                for (size_t i = 0; i < passo; i++) lexer_avancar_ascii(&l);
            }
            t.tipo = TOK_IDENT;
            t.texto = v_strndup(l.fonte + inicio, l.pos - inicio);
        } else {
            char msg[128];
            snprintf(msg, sizeof(msg), "caractere inválido «%.4s»", l.fonte + l.pos);
            return lexer_erro(&l, erro, "VIN001", msg, linha, coluna);
        }
        lexer_adicionar(&l, t);
    }

    *saida = l.tokens;
    *n = l.ntokens;
    return 1;
}
