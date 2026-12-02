/* Análise sintática descendente recursiva com precedência de Pratt. */
#include "vinculo.h"

#include <stdlib.h>
#include <string.h>

typedef struct {
    Token *tokens;
    int n;
    int pos;
    const char *nome;
    Erro *erro;
    int falhou;
} Parser;

static Token *atual(Parser *p) {
    if (p->pos < 0) p->pos = 0;
    if (p->pos >= p->n) return &p->tokens[p->n - 1];
    return &p->tokens[p->pos];
}

static Trecho trecho_atual(Parser *p) {
    Token *t = atual(p);
    Trecho tr;
    tr.inicio.linha = t->linha;
    tr.inicio.coluna = t->coluna;
    tr.inicio.deslocamento = 0;
    tr.fim = tr.inicio;
    return tr;
}

static Token *avancar(Parser *p) {
    Token *t = atual(p);
    if (p->pos < p->n - 1) p->pos++;
    return t;
}

static int no_fim(Parser *p) {
    for (int i = p->pos; i < p->n; i++) {
        if (p->tokens[i].tipo != TOK_FIM) return 0;
    }
    return 1;
}

static int falhar(Parser *p, const char *codigo, const char *mensagem) {
    if (!p->falhou) {
        erro_definir(p->erro, codigo, mensagem, trecho_atual(p));
        p->falhou = 1;
    }
    return 0;
}

static int falhar_descrito(Parser *p, const char *codigo, const char *esperado) {
    char *msg = v_formatar("esperado %s, encontrado %s", esperado, token_descrever(atual(p)));
    int r = falhar(p, codigo, msg);
    free(msg);
    return r;
}

static int e_ident(Parser *p, const char *texto) {
    Token *t = atual(p);
    return t->tipo == TOK_IDENT && t->texto && strcmp(t->texto, texto) == 0;
}

static char *consumir_ident(Parser *p) {
    Token *t = atual(p);
    if (t->tipo != TOK_IDENT) return NULL;
    char *s = v_strdup(t->texto);
    avancar(p);
    return s;
}

static char *esperar_ident(Parser *p, const char *contexto) {
    char *s = consumir_ident(p);
    if (!s) {
        char *esperado = v_formatar("identificador %s", contexto);
        falhar_descrito(p, "VIN010", esperado);
        free(esperado);
        return v_strdup("«erro»");
    }
    return s;
}

static const char *token_descrever_tipo(TokenTipo tipo) {
    Token t;
    memset(&t, 0, sizeof(t));
    t.tipo = tipo;
    return token_descrever(&t);
}

static int esperar(Parser *p, TokenTipo tipo, const char *contexto) {
    Token *t = atual(p);
    if (t->tipo == tipo) {
        avancar(p);
        return 1;
    }
    char *esperado = v_formatar("%s %s", token_descrever_tipo(tipo), contexto);
    falhar_descrito(p, "VIN011", esperado);
    free(esperado);
    return 0;
}

static void saltar_separadores(Parser *p) {
    while (atual(p)->tipo == TOK_SEPARADOR || atual(p)->tipo == TOK_FIM) {
        if (no_fim(p)) break;
        avancar(p);
    }
}

static int consumir_separador(Parser *p) {
    Token *t = atual(p);
    if (t->tipo == TOK_SEPARADOR || t->tipo == TOK_FIM) {
        if (t->tipo != TOK_FIM) avancar(p);
        return 1;
    }
    return falhar(p, "VIN012", "esperado «.» ou «;» ao final da declaração");
}

static Expr *expr_novo(ExprTipo tipo, Trecho t) {
    Expr *e = v_calloc(1, sizeof(Expr));
    e->tipo = tipo;
    e->trecho = t;
    return e;
}

static Stmt *stmt_novo(StmtTipo tipo, Trecho t) {
    Stmt *s = v_calloc(1, sizeof(Stmt));
    s->tipo = tipo;
    s->trecho = t;
    return s;
}

static Item *item_novo(ItemTipo tipo, Trecho t) {
    Item *i = v_calloc(1, sizeof(Item));
    i->tipo = tipo;
    i->trecho = t;
    return i;
}

/* ------------------------------------------------------------------ */
/* Tipos                                                               */
/* ------------------------------------------------------------------ */

Tipo *tipo_novo(TipoTipo t) {
    Tipo *r = v_calloc(1, sizeof(Tipo));
    r->tipo = t;
    return r;
}

char *tipo_rotulo(const Tipo *t) {
    if (!t) return v_strdup("Qualquer");
    switch (t->tipo) {
        case TIPO_INTEIRO: return v_strdup("Inteiro");
        case TIPO_NATURAL: return v_strdup("Natural");
        case TIPO_DECIMAL: return v_strdup("Decimal");
        case TIPO_REAL: return v_strdup("Real");
        case TIPO_TEXTO: return v_strdup("Texto");
        case TIPO_CARACTERE: return v_strdup("Caractere");
        case TIPO_LOGICO: return v_strdup("Lógico");
        case TIPO_LISTA: return v_formatar("Lista[%s]", tipo_rotulo(t->a));
        case TIPO_CONJUNTO: return v_formatar("Conjunto[%s]", tipo_rotulo(t->a));
        case TIPO_MAPA: return v_formatar("Mapa[%s, %s]", tipo_rotulo(t->a), tipo_rotulo(t->b));
        case TIPO_TUPLA: {
            Buf b;
            buf_iniciar(&b);
            buf_adicionar(&b, "Tupla[");
            for (int i = 0; i < t->nitens; i++) {
                if (i) buf_adicionar(&b, "; ");
                buf_adicionar(&b, tipo_rotulo(t->itens[i]));
            }
            buf_adicionar(&b, "]");
            return buf_terminar(&b);
        }
        case TIPO_OPCIONAL: return v_formatar("Opcional[%s]", tipo_rotulo(t->a));
        case TIPO_RESULTADO: return v_formatar("Resultado[%s]", tipo_rotulo(t->a));
        case TIPO_NOME: return v_strdup(t->nome ? t->nome : "Qualquer");
    }
    return v_strdup("Qualquer");
}

static Tipo *parse_tipo(Parser *p);

static Tipo *parse_tipo_base(Parser *p) {
    char *nome = esperar_ident(p, "de tipo");
    if (!nome) return tipo_novo(TIPO_NOME);
    Tipo *t = NULL;
    if (strcmp(nome, "Inteiro") == 0) t = tipo_novo(TIPO_INTEIRO);
    else if (strcmp(nome, "Natural") == 0) t = tipo_novo(TIPO_NATURAL);
    else if (strcmp(nome, "Decimal") == 0) t = tipo_novo(TIPO_DECIMAL);
    else if (strcmp(nome, "Real") == 0) t = tipo_novo(TIPO_REAL);
    else if (strcmp(nome, "Texto") == 0) t = tipo_novo(TIPO_TEXTO);
    else if (strcmp(nome, "Caractere") == 0) t = tipo_novo(TIPO_CARACTERE);
    else if (strcmp(nome, "Lógico") == 0 || strcmp(nome, "Logico") == 0) t = tipo_novo(TIPO_LOGICO);
    else if (strcmp(nome, "Lista") == 0 || strcmp(nome, "Conjunto") == 0 ||
             strcmp(nome, "Opcional") == 0 || strcmp(nome, "Resultado") == 0) {
        TipoTipo tt = strcmp(nome, "Lista") == 0 ? TIPO_LISTA
                    : strcmp(nome, "Conjunto") == 0 ? TIPO_CONJUNTO
                    : strcmp(nome, "Opcional") == 0 ? TIPO_OPCIONAL : TIPO_RESULTADO;
        t = tipo_novo(tt);
        if (atual(p)->tipo == TOK_ABRE_COLCHETE) {
            avancar(p);
            t->a = parse_tipo(p);
            esperar(p, TOK_FECHA_COLCHETE, "no tipo genérico");
        } else {
            t->a = tipo_novo(TIPO_NOME);
            t->a->nome = v_strdup("Qualquer");
        }
    } else if (strcmp(nome, "Mapa") == 0) {
        t = tipo_novo(TIPO_MAPA);
        if (atual(p)->tipo == TOK_ABRE_COLCHETE) {
            avancar(p);
            t->a = parse_tipo(p);
            if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
            t->b = parse_tipo(p);
            esperar(p, TOK_FECHA_COLCHETE, "no tipo Mapa");
        } else {
            t->a = tipo_novo(TIPO_TEXTO);
            t->b = tipo_novo(TIPO_NOME);
            t->b->nome = v_strdup("Qualquer");
        }
    } else if (strcmp(nome, "Tupla") == 0) {
        t = tipo_novo(TIPO_TUPLA);
        if (atual(p)->tipo == TOK_ABRE_COLCHETE) {
            avancar(p);
            int cap = 4;
            t->itens = v_malloc(sizeof(Tipo *) * (size_t)cap);
            while (!p->falhou && atual(p)->tipo != TOK_FECHA_COLCHETE) {
                if (t->nitens == cap) {
                    cap *= 2;
                    t->itens = v_realloc(t->itens, sizeof(Tipo *) * (size_t)cap);
                }
                t->itens[t->nitens++] = parse_tipo(p);
                if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
                else break;
            }
            esperar(p, TOK_FECHA_COLCHETE, "no tipo Tupla");
        }
    } else {
        t = tipo_novo(TIPO_NOME);
        t->nome = nome;
        return t;
    }
    free(nome);
    return t;
}

static Tipo *parse_tipo(Parser *p) {
    return parse_tipo_base(p);
}

/* ------------------------------------------------------------------ */
/* Sub-analisadores de blocos                                          */
/* ------------------------------------------------------------------ */

static int novo_parser(const char *fonte, const char *nome, Parser *saida, Erro *erro) {
    Token *tokens = NULL;
    int n = 0;
    if (!lexar(fonte, nome, &tokens, &n, erro)) return 0;
    memset(saida, 0, sizeof(*saida));
    saida->tokens = tokens;
    saida->n = n;
    saida->pos = 0;
    saida->nome = nome;
    saida->erro = erro;
    return 1;
}

static char *parse_bloco(Parser *p) {
    Token *t = atual(p);
    if (t->tipo == TOK_BLOCO || t->tipo == TOK_TEXTO) {
        avancar(p);
        return v_strdup(t->texto ? t->texto : "");
    }
    falhar_descrito(p, "VIN015", "bloco «...»");
    return v_strdup("");
}

/* ------------------------------------------------------------------ */
/* Expressões                                                          */
/* ------------------------------------------------------------------ */

static Expr *parse_expressao(Parser *p);
static Procura *parse_procura(Parser *p);
static Stmt *parse_comando(Parser *p);

static void adicionar_expr(Expr ***lista, int *n, int *cap, Expr *e) {
    if (*n == *cap) {
        *cap = *cap ? *cap * 2 : 4;
        *lista = v_realloc(*lista, sizeof(Expr *) * (size_t)*cap);
    }
    (*lista)[(*n)++] = e;
}

static Expr *parse_posfixo(Parser *p) {
    Expr *expr = NULL;
    Trecho t = trecho_atual(p);
    Token *tok = avancar(p);
    switch (tok->tipo) {
        case TOK_INTEIRO:
            expr = expr_novo(E_INTEIRO, t);
            expr->u.inteiro = tok->inteiro;
            break;
        case TOK_DECIMAL:
            expr = expr_novo(E_DECIMAL, t);
            expr->u.decimal = tok->decimal;
            break;
        case TOK_TEXTO:
            expr = expr_novo(E_TEXTO, t);
            expr->u.texto = v_strdup(tok->texto ? tok->texto : "");
            break;
        case TOK_INTERROGACAO: {
            char *nome = esperar_ident(p, "após «?»");
            expr = expr_novo(E_DESCONHECIDA, t);
            expr->u.nome = nome;
            break;
        }
        case TOK_ABRE_ANGULAR: {
            Expr **itens = NULL;
            int n = 0, cap = 0;
            if (atual(p)->tipo != TOK_FECHA_ANGULAR) {
                for (;;) {
                    adicionar_expr(&itens, &n, &cap, parse_expressao(p));
                    if (p->falhou || n == 0) break;
                    if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
                    else break;
                }
            }
            esperar(p, TOK_FECHA_ANGULAR, "na tupla");
            if (n == 1) {
                expr = expr_novo(E_BLOCO, t);
                expr->u.bloco = itens[0];
            } else {
                expr = expr_novo(E_TUPLA, t);
                expr->u.lista.itens = itens;
                expr->u.lista.n = n;
            }
            break;
        }
        case TOK_ABRE_PARENTESE: {
            expr = parse_expressao(p);
            esperar(p, TOK_FECHA_PARENTESE, "no agrupamento");
            break;
        }
        case TOK_ABRE_COLCHETE: {
            Expr **itens = NULL;
            int n = 0, cap = 0;
            if (atual(p)->tipo != TOK_FECHA_COLCHETE) {
                for (;;) {
                    adicionar_expr(&itens, &n, &cap, parse_expressao(p));
                    if (p->falhou) break;
                    if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
                    else break;
                }
            }
            esperar(p, TOK_FECHA_COLCHETE, "na lista");
            expr = expr_novo(E_LISTA, t);
            expr->u.lista.itens = itens;
            expr->u.lista.n = n;
            break;
        }
        case TOK_ABRE_CHAVE: {
            Expr **itens = NULL;
            int n = 0, cap = 0;
            if (atual(p)->tipo != TOK_FECHA_CHAVE) {
                for (;;) {
                    adicionar_expr(&itens, &n, &cap, parse_expressao(p));
                    if (p->falhou) break;
                    if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
                    else break;
                }
            }
            esperar(p, TOK_FECHA_CHAVE, "no conjunto");
            Expr *fn = expr_novo(E_VARIAVEL, t);
            fn->u.nome = v_strdup("conjunto");
            expr = expr_novo(E_CHAMADA, t);
            expr->u.chamada.funcao = fn;
            expr->u.chamada.argumentos = itens;
            expr->u.chamada.n = n;
            break;
        }
        case TOK_IDENT: {
            if (strcmp(tok->texto, "verdadeiro") == 0) {
                expr = expr_novo(E_LOGICO, t);
                expr->u.logico = 1;
            } else if (strcmp(tok->texto, "falso") == 0) {
                expr = expr_novo(E_LOGICO, t);
                expr->u.logico = 0;
            } else if (strcmp(tok->texto, "nulo") == 0) {
                expr = expr_novo(E_NULO, t);
            } else if (strcmp(tok->texto, "se") == 0) {
                Expr *cond = parse_expressao(p);
                if (!e_ident(p, "então") && !e_ident(p, "entao")) {
                    falhar_descrito(p, "VIN022", "«então»");
                    expr = expr_novo(E_NULO, t);
                    break;
                }
                avancar(p);
                Expr *entao = parse_expressao(p);
                if (!e_ident(p, "senão") && !e_ident(p, "senao")) {
                    falhar_descrito(p, "VIN022", "«senão»");
                    expr = expr_novo(E_NULO, t);
                    break;
                }
                avancar(p);
                Expr *senao = parse_expressao(p);
                expr = expr_novo(E_SE, t);
                expr->u.se.condicao = cond;
                expr->u.se.entao = entao;
                expr->u.se.senao = senao;
            } else if (strcmp(tok->texto, "procurar") == 0) {
                p->pos--;
                Procura *pr = parse_procura(p);
                expr = expr_novo(E_PROCURA, t);
                expr->u.procura = pr;
            } else {
                expr = expr_novo(E_VARIAVEL, t);
                expr->u.nome = v_strdup(tok->texto);
            }
            break;
        }
        default:
            falhar_descrito(p, "VIN021", "expressão");
            return expr_novo(E_NULO, t);
    }

    /* Pós-fixos. */
    for (;;) {
        Token *at = atual(p);
        if (at->tipo == TOK_PONTO) {
            avancar(p);
            char *campo = esperar_ident(p, "após «.»");
            Expr *m = expr_novo(E_MEMBRO, t);
            m->u.membro.objeto = expr;
            m->u.membro.campo = campo;
            expr = m;
        } else if (at->tipo == TOK_ABRE_COLCHETE) {
            avancar(p);
            Expr *indice = parse_expressao(p);
            esperar(p, TOK_FECHA_COLCHETE, "no índice");
            Expr *fn = expr_novo(E_VARIAVEL, t);
            fn->u.nome = v_strdup("índice");
            Expr **args = v_malloc(sizeof(Expr *) * 2);
            args[0] = expr;
            args[1] = indice;
            Expr *c = expr_novo(E_CHAMADA, t);
            c->u.chamada.funcao = fn;
            c->u.chamada.argumentos = args;
            c->u.chamada.n = 2;
            expr = c;
        } else if (at->tipo == TOK_ABRE_PARENTESE) {
            avancar(p);
            Expr **args = NULL;
            int n = 0, cap = 0;
            if (atual(p)->tipo != TOK_FECHA_PARENTESE) {
                for (;;) {
                    adicionar_expr(&args, &n, &cap, parse_expressao(p));
                    if (p->falhou) break;
                    if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
                    else break;
                }
            }
            esperar(p, TOK_FECHA_PARENTESE, "na chamada");
            Expr *c = expr_novo(E_CHAMADA, t);
            c->u.chamada.funcao = expr;
            c->u.chamada.argumentos = args;
            c->u.chamada.n = n;
            expr = c;
        } else if (at->tipo == TOK_ABRE_ANGULAR) {
            if (expr->tipo != E_VARIAVEL) {
                falhar(p, "VIN020", "chamada relacional exige um nome de relação");
                return expr;
            }
            avancar(p);
            Expr **args = NULL;
            int n = 0, cap = 0;
            if (atual(p)->tipo != TOK_FECHA_ANGULAR) {
                for (;;) {
                    adicionar_expr(&args, &n, &cap, parse_expressao(p));
                    if (p->falhou) break;
                    if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
                    else break;
                }
            }
            esperar(p, TOK_FECHA_ANGULAR, "na lista de argumentos");
            Expr *c = expr_novo(E_CHAMADA_RELACAO, t);
            c->u.chamada_relacao.nome = expr->u.nome;
            c->u.chamada_relacao.argumentos = args;
            c->u.chamada_relacao.n = n;
            expr = c;
        } else {
            break;
        }
    }
    return expr;
}

static Expr *parse_unario(Parser *p) {
    if (atual(p)->tipo == TOK_MENOS) {
        Trecho t = trecho_atual(p);
        avancar(p);
        Expr *e = expr_novo(E_UNARIO, t);
        e->u.unario.operador = OPU_NEGACAO;
        e->u.unario.operando = parse_unario(p);
        return e;
    }
    if (e_ident(p, "não") || e_ident(p, "nao")) {
        Trecho t = trecho_atual(p);
        avancar(p);
        Expr *e = expr_novo(E_UNARIO, t);
        e->u.unario.operador = OPU_NAO;
        e->u.unario.operando = parse_unario(p);
        return e;
    }
    return parse_posfixo(p);
}

static int operador_binario(Parser *p, OperadorBinario *op, int *precedencia, int *assoc_direita) {
    Token *t = atual(p);
    *assoc_direita = 0;
    switch (t->tipo) {
        case TOK_MAIS: *op = OP_SOMA; *precedencia = 4; return 1;
        case TOK_MENOS: *op = OP_SUBTRACAO; *precedencia = 4; return 1;
        case TOK_VEZES: *op = OP_MULTIPLICACAO; *precedencia = 5; return 1;
        case TOK_DIVIDIR: *op = OP_DIVISAO; *precedencia = 5; return 1;
        case TOK_RESTO: *op = OP_RESTO; *precedencia = 5; return 1;
        case TOK_POTENCIA: *op = OP_POTENCIA; *precedencia = 6; *assoc_direita = 1; return 1;
        case TOK_IGUALDADE: *op = OP_IGUAL; *precedencia = 3; return 1;
        case TOK_DIFERENTE: *op = OP_DIFERENTE; *precedencia = 3; return 1;
        case TOK_MENOR: *op = OP_MENOR; *precedencia = 3; return 1;
        case TOK_MENOR_IGUAL: *op = OP_MENOR_IGUAL; *precedencia = 3; return 1;
        case TOK_MAIOR: *op = OP_MAIOR; *precedencia = 3; return 1;
        case TOK_MAIOR_IGUAL: *op = OP_MAIOR_IGUAL; *precedencia = 3; return 1;
        case TOK_IDENT:
            if (strcmp(t->texto, "e") == 0) {
                *op = OP_E;
                *precedencia = 2;
                return 1;
            }
            if (strcmp(t->texto, "ou") == 0) {
                *op = OP_OU;
                *precedencia = 1;
                return 1;
            }
            return 0;
        default:
            return 0;
    }
}

static Expr *expr_prec(Parser *p, int minimo) {
    Expr *esquerda = parse_unario(p);
    for (;;) {
        OperadorBinario op;
        int prec, assoc;
        if (!operador_binario(p, &op, &prec, &assoc)) break;
        if (prec < minimo) break;
        Trecho t = trecho_atual(p);
        avancar(p);
        Expr *direita = expr_prec(p, assoc ? prec : prec + 1);
        Expr *b = expr_novo(E_BINARIO, t);
        b->u.binario.esquerda = esquerda;
        b->u.binario.direita = direita;
        b->u.binario.operador = op;
        esquerda = b;
    }
    return esquerda;
}

static Expr *parse_expressao(Parser *p) {
    return expr_prec(p, 0);
}

/* ------------------------------------------------------------------ */
/* Procura                                                             */
/* ------------------------------------------------------------------ */

static DominioAst parse_dominio(Parser *p) {
    DominioAst d;
    memset(&d, 0, sizeof(d));
    if (e_ident(p, "inteiros") || e_ident(p, "inteiro")) avancar(p);
    if (e_ident(p, "de")) avancar(p);
    if (atual(p)->tipo == TOK_ABRE_CHAVE) {
        avancar(p);
        d.tipo = DOM_CONJUNTO;
        int cap = 0;
        while (atual(p)->tipo != TOK_FECHA_CHAVE && !p->falhou) {
            if (d.nvalores == cap) {
                cap = cap ? cap * 2 : 4;
                d.valores = v_realloc(d.valores, sizeof(Expr *) * (size_t)cap);
            }
            d.valores[d.nvalores++] = parse_expressao(p);
            if (atual(p)->tipo == TOK_VIRGULA || atual(p)->tipo == TOK_SEPARADOR) avancar(p);
            else break;
        }
        esperar(p, TOK_FECHA_CHAVE, "no domínio enumerado");
        return d;
    }
    d.tipo = DOM_INTERVALO;
    d.minimo = parse_expressao(p);
    if (!e_ident(p, "até") && !e_ident(p, "ate")) {
        falhar_descrito(p, "VIN022", "«até»");
        d.maximo = expr_novo(E_INTEIRO, trecho_atual(p));
        return d;
    }
    avancar(p);
    d.maximo = parse_expressao(p);
    return d;
}

static Procura *parse_procura(Parser *p) {
    Procura *pr = v_calloc(1, sizeof(Procura));
    if (e_ident(p, "procurar")) avancar(p);
    int cap = 0;
    if (atual(p)->tipo == TOK_ABRE_ANGULAR) {
        avancar(p);
        if (atual(p)->tipo != TOK_FECHA_ANGULAR) {
            for (;;) {
                if (pr->nvariaveis == cap) {
                    cap = cap ? cap * 2 : 4;
                    pr->variaveis = v_realloc(pr->variaveis, sizeof(char *) * (size_t)cap);
                }
                pr->variaveis[pr->nvariaveis++] = esperar_ident(p, "de incógnita");
                if (atual(p)->tipo == TOK_SEPARADOR || atual(p)->tipo == TOK_VIRGULA) avancar(p);
                else break;
            }
        }
        esperar(p, TOK_FECHA_ANGULAR, "na lista de incógnitas");
    } else {
        pr->variaveis = v_malloc(sizeof(char *));
        pr->variaveis[0] = esperar_ident(p, "de incógnita");
        pr->nvariaveis = 1;
    }
    if (!e_ident(p, "domínio") && !e_ident(p, "dominio")) {
        falhar_descrito(p, "VIN022", "«domínio»");
        return pr;
    }
    avancar(p);
    pr->dominio = parse_dominio(p);
    if (!e_ident(p, "sujeito")) {
        falhar_descrito(p, "VIN022", "«sujeito a»");
        return pr;
    }
    avancar(p);
    if (!e_ident(p, "a")) {
        falhar_descrito(p, "VIN022", "«a»");
        return pr;
    }
    avancar(p);
    char *bloco = parse_bloco(p);
    Parser sub;
    Erro suberro;
    memset(&suberro, 0, sizeof(suberro));
    if (!novo_parser(bloco, "<restrições>", &sub, &suberro)) {
        *p->erro = suberro;
        p->falhou = 1;
        return pr;
    }
    int rcap = 0;
    while (!no_fim(&sub) && !sub.falhou) {
        saltar_separadores(&sub);
        if (no_fim(&sub)) break;
        Expr *e = parse_expressao(&sub);
        if (pr->nrestricoes == rcap) {
            rcap = rcap ? rcap * 2 : 4;
            pr->restricoes = v_realloc(pr->restricoes, sizeof(Expr *) * (size_t)rcap);
        }
        pr->restricoes[pr->nrestricoes++] = e;
        consumir_separador(&sub);
    }
    if (sub.falhou) {
        *p->erro = suberro;
        p->falhou = 1;
        return pr;
    }
    int ocap = 0;
    for (;;) {
        int sentido;
        if (e_ident(p, "minimizar")) sentido = 0;
        else if (e_ident(p, "maximizar")) sentido = 1;
        else break;
        avancar(p);
        Expr *e = parse_expressao(p);
        if (pr->nobjetivos == ocap) {
            ocap = ocap ? ocap * 2 : 2;
            pr->objetivos = v_realloc(pr->objetivos, sizeof(ObjetivoAst) * (size_t)ocap);
        }
        pr->objetivos[pr->nobjetivos].sentido = sentido;
        pr->objetivos[pr->nobjetivos].expressao = e;
        pr->nobjetivos++;
        if (e_ident(p, "depois")) avancar(p);
        else break;
    }
    pr->entrega = 0;
    if (e_ident(p, "entregar")) {
        avancar(p);
        char *alvo = esperar_ident(p, "após «entregar»");
        pr->entrega = (strcmp(alvo, "melhor_solução") == 0 || strcmp(alvo, "melhor_solucao") == 0) ? 1 : 0;
        free(alvo);
    }
    if (e_ident(p, "limite")) {
        avancar(p);
        Token *t = avancar(p);
        if (t->tipo == TOK_INTEIRO) {
            pr->limite_segundos = (double)t->inteiro;
            pr->tem_limite = 1;
        } else if (t->tipo == TOK_DECIMAL) {
            pr->limite_segundos = (double)t->decimal / (double)ESCALA_DECIMAL;
            pr->tem_limite = 1;
        } else {
            falhar_descrito(p, "VIN016", "número após «limite»");
        }
        if (e_ident(p, "segundos") || e_ident(p, "segundo")) avancar(p);
    }
    return pr;
}

/* ------------------------------------------------------------------ */
/* Parâmetros, campos, acessos                                         */
/* ------------------------------------------------------------------ */

static Parametro *parse_parametros_angulares(Parser *p, int *nparametros) {
    *nparametros = 0;
    if (atual(p)->tipo != TOK_ABRE_ANGULAR) {
        falhar_descrito(p, "VIN022", "«⟨»");
        return NULL;
    }
    avancar(p);
    Parametro *params = NULL;
    int cap = 0;
    if (atual(p)->tipo != TOK_FECHA_ANGULAR) {
        for (;;) {
            if (*nparametros == cap) {
                cap = cap ? cap * 2 : 4;
                params = v_realloc(params, sizeof(Parametro) * (size_t)cap);
            }
            Parametro pa;
            memset(&pa, 0, sizeof(pa));
            pa.trecho = trecho_atual(p);
            pa.nome = esperar_ident(p, "de parâmetro");
            if (atual(p)->tipo == TOK_DOIS_PONTOS) {
                avancar(p);
                pa.tipo = parse_tipo(p);
            } else {
                pa.tipo = tipo_novo(TIPO_NOME);
                pa.tipo->nome = v_strdup("Qualquer");
            }
            params[(*nparametros)++] = pa;
            if (atual(p)->tipo == TOK_SEPARADOR || atual(p)->tipo == TOK_VIRGULA) avancar(p);
            else break;
        }
    }
    esperar(p, TOK_FECHA_ANGULAR, "na lista de parâmetros");
    return params;
}

static Expr **parse_argumentos_angulares(Parser *p, int *nargumentos) {
    *nargumentos = 0;
    if (atual(p)->tipo != TOK_ABRE_ANGULAR) {
        falhar_descrito(p, "VIN022", "«⟨»");
        return NULL;
    }
    avancar(p);
    Expr **args = NULL;
    int cap = 0;
    if (atual(p)->tipo != TOK_FECHA_ANGULAR) {
        for (;;) {
            if (*nargumentos == cap) {
                cap = cap ? cap * 2 : 4;
                args = v_realloc(args, sizeof(Expr *) * (size_t)cap);
            }
            args[(*nargumentos)++] = parse_expressao(p);
            if (atual(p)->tipo == TOK_SEPARADOR || atual(p)->tipo == TOK_VIRGULA) avancar(p);
            else break;
        }
    }
    esperar(p, TOK_FECHA_ANGULAR, "na lista de argumentos");
    return args;
}

static int parse_campos(Parser *p, Campo **campos, int *ncampos, Expr ***invariantes, int *ninvariantes) {
    *campos = NULL;
    *ncampos = 0;
    *invariantes = NULL;
    *ninvariantes = 0;
    int ccap = 0, icap = 0;
    while (!no_fim(p) && !p->falhou) {
        saltar_separadores(p);
        if (no_fim(p)) break;
        if (e_ident(p, "exigir")) {
            avancar(p);
            Expr *e = parse_expressao(p);
            if (*ninvariantes == icap) {
                icap = icap ? icap * 2 : 4;
                *invariantes = v_realloc(*invariantes, sizeof(Expr *) * (size_t)icap);
            }
            (*invariantes)[(*ninvariantes)++] = e;
            consumir_separador(p);
            continue;
        }
        Campo c;
        memset(&c, 0, sizeof(c));
        c.trecho = trecho_atual(p);
        c.nome = esperar_ident(p, "de campo");
        esperar(p, TOK_DOIS_PONTOS, "após o nome do campo");
        c.tipo = parse_tipo(p);
        for (;;) {
            if (e_ident(p, "único") || e_ident(p, "unico")) {
                c.unico = 1;
                avancar(p);
            } else if (e_ident(p, "obrigatório") || e_ident(p, "obrigatorio")) {
                c.obrigatorio = 1;
                avancar(p);
            } else {
                break;
            }
        }
        if (atual(p)->tipo == TOK_ATRIBUICAO) {
            avancar(p);
            c.padrao = parse_expressao(p);
        }
        consumir_separador(p);
        if (*ncampos == ccap) {
            ccap = ccap ? ccap * 2 : 4;
            *campos = v_realloc(*campos, sizeof(Campo) * (size_t)ccap);
        }
        (*campos)[(*ncampos)++] = c;
    }
    return !p->falhou;
}

static int parse_casos(Parser *p, CasoResultado **casos, int *ncasos) {
    *casos = NULL;
    *ncasos = 0;
    int cap = 0;
    while (!no_fim(p) && !p->falhou) {
        saltar_separadores(p);
        if (no_fim(p)) break;
        if (!e_ident(p, "caso")) {
            falhar_descrito(p, "VIN022", "«caso»");
            return 0;
        }
        CasoResultado c;
        memset(&c, 0, sizeof(c));
        c.trecho = trecho_atual(p);
        avancar(p);
        c.estado = esperar_ident(p, "de estado");
        if (atual(p)->tipo == TOK_DOIS_PONTOS) avancar(p);
        int ccap = 0;
        while (!no_fim(p) && !e_ident(p, "caso") && !p->falhou) {
            Stmt *s = NULL;
            /* Declaração de comando: reutiliza o analisador de comandos. */
            s = parse_comando(p);
            if (!s) break;
            if (c.ncorpo == ccap) {
                ccap = ccap ? ccap * 2 : 4;
                c.corpo = v_realloc(c.corpo, sizeof(Stmt *) * (size_t)ccap);
            }
            c.corpo[c.ncorpo++] = s;
            saltar_separadores(p);
        }
        if (*ncasos == cap) {
            cap = cap ? cap * 2 : 4;
            *casos = v_realloc(*casos, sizeof(CasoResultado) * (size_t)cap);
        }
        (*casos)[(*ncasos)++] = c;
    }
    return !p->falhou;
}

static Stmt **parse_statements_bloco(Parser *p, const char *nome, int *n) {
    char *bloco = parse_bloco(p);
    Parser sub;
    Erro suberro;
    memset(&suberro, 0, sizeof(suberro));
    if (!novo_parser(bloco, nome, &sub, &suberro)) {
        *p->erro = suberro;
        p->falhou = 1;
        *n = 0;
        return NULL;
    }
    Stmt **lista = NULL;
    int cap = 0;
    *n = 0;
    while (!no_fim(&sub) && !sub.falhou) {
        saltar_separadores(&sub);
        if (no_fim(&sub)) break;
        Stmt *s = parse_comando(&sub);
        if (!s) break;
        if (*n == cap) {
            cap = cap ? cap * 2 : 4;
            lista = v_realloc(lista, sizeof(Stmt *) * (size_t)cap);
        }
        lista[(*n)++] = s;
    }
    if (sub.falhou) {
        *p->erro = suberro;
        p->falhou = 1;
    }
    return lista;
}

static Stmt *parse_comando(Parser *p) {
    Trecho t = trecho_atual(p);
    if (e_ident(p, "valor")) {
        avancar(p);
        Stmt *s = stmt_novo(S_VALOR, t);
        s->u.valor.nome = esperar_ident(p, "após «valor»");
        if (atual(p)->tipo == TOK_DOIS_PONTOS) {
            avancar(p);
            s->u.valor.tipo_declarado = parse_tipo(p);
        }
        esperar(p, TOK_ATRIBUICAO, "na inicialização");
        s->u.valor.valor = parse_expressao(p);
        consumir_separador(p);
        return s;
    }
    if (e_ident(p, "revelar")) {
        avancar(p);
        Stmt *s = stmt_novo(S_REVELAR, t);
        s->u.revelar = parse_expressao(p);
        consumir_separador(p);
        return s;
    }
    if (e_ident(p, "devolver")) {
        avancar(p);
        Stmt *s = stmt_novo(S_DEVOLVER, t);
        s->u.devolver = parse_expressao(p);
        consumir_separador(p);
        return s;
    }
    if (e_ident(p, "se")) {
        avancar(p);
        Stmt *s = stmt_novo(S_SE, t);
        s->u.se.condicao = parse_expressao(p);
        s->u.se.entao = parse_statements_bloco(p, "<se>", &s->u.se.nentao);
        if (e_ident(p, "senão") || e_ident(p, "senao")) {
            avancar(p);
            s->u.se.senao = parse_statements_bloco(p, "<senão>", &s->u.se.nsenao);
        }
        return s;
    }
    if (e_ident(p, "enquanto")) {
        avancar(p);
        Stmt *s = stmt_novo(S_ENQUANTO, t);
        s->u.enquanto.condicao = parse_expressao(p);
        s->u.enquanto.corpo = parse_statements_bloco(p, "<enquanto>", &s->u.enquanto.ncorpo);
        return s;
    }
    if (e_ident(p, "para")) {
        avancar(p);
        Stmt *s = stmt_novo(S_PARA, t);
        s->u.para.variavel = esperar_ident(p, "após «para»");
        if (!e_ident(p, "em")) {
            falhar_descrito(p, "VIN022", "«em»");
            return s;
        }
        avancar(p);
        s->u.para.colecao = parse_expressao(p);
        s->u.para.corpo = parse_statements_bloco(p, "<para>", &s->u.para.ncorpo);
        return s;
    }
    if (e_ident(p, "procurar")) {
        Stmt *s = stmt_novo(S_PROCURAR, t);
        s->u.procura = parse_procura(p);
        consumir_separador(p);
        return s;
    }
    if (e_ident(p, "examinar")) {
        avancar(p);
        Stmt *s = stmt_novo(S_EXAMINAR, t);
        s->u.examinar.resultado = parse_expressao(p);
        char *bloco = parse_bloco(p);
        Parser sub;
        Erro suberro;
        memset(&suberro, 0, sizeof(suberro));
        if (!novo_parser(bloco, "<examinar>", &sub, &suberro)) {
            *p->erro = suberro;
            p->falhou = 1;
            return s;
        }
        parse_casos(&sub, &s->u.examinar.casos, &s->u.examinar.ncasos);
        if (sub.falhou) {
            *p->erro = suberro;
            p->falhou = 1;
        }
        return s;
    }
    if (e_ident(p, "iniciar") || e_ident(p, "confirmar") || e_ident(p, "reverter")) {
        const char *qual = atual(p)->texto;
        if (p->pos + 1 < p->n && p->tokens[p->pos + 1].tipo == TOK_IDENT &&
            (strcmp(p->tokens[p->pos + 1].texto, "transação") == 0 ||
             strcmp(p->tokens[p->pos + 1].texto, "transacao") == 0)) {
            avancar(p);
            avancar(p);
            Stmt *s = stmt_novo(strcmp(qual, "iniciar") == 0 ? S_INICIAR_TRANSACAO
                                : strcmp(qual, "confirmar") == 0 ? S_CONFIRMAR_TRANSACAO
                                : S_REVERTER_TRANSACAO, t);
            consumir_separador(p);
            return s;
        }
    }
    Expr *esquerda = parse_expressao(p);
    if (atual(p)->tipo == TOK_ATRIBUICAO) {
        avancar(p);
        Stmt *s = stmt_novo(S_ATRIBUIR, t);
        s->u.atribuir.alvo = esquerda;
        s->u.atribuir.valor = parse_expressao(p);
        consumir_separador(p);
        return s;
    }
    consumir_separador(p);
    Stmt *s = stmt_novo(S_EXPRESSAO, t);
    s->u.expressao = esquerda;
    return s;
}

/* ------------------------------------------------------------------ */
/* Itens                                                               */
/* ------------------------------------------------------------------ */

static Item *parse_item(Parser *p);

static Item *parse_entidade(Parser *p, ItemTipo tipo, Trecho t) {
    Item *i = item_novo(tipo, t);
    i->nome = esperar_ident(p, tipo == I_ENTIDADE ? "após «entidade»" : "após «tabela»");
    char *bloco = parse_bloco(p);
    Parser sub;
    Erro suberro;
    memset(&suberro, 0, sizeof(suberro));
    if (!novo_parser(bloco, tipo == I_ENTIDADE ? "<entidade>" : "<tabela>", &sub, &suberro)) {
        *p->erro = suberro;
        p->falhou = 1;
        return i;
    }
    parse_campos(&sub, &i->campos, &i->ncampos, &i->invariantes, &i->ninvariantes);
    if (sub.falhou) {
        *p->erro = suberro;
        p->falhou = 1;
    }
    return i;
}

static Item *parse_relacao(Parser *p, Trecho t) {
    Item *i = item_novo(I_RELACAO, t);
    i->nome = esperar_ident(p, "após «relação»");
    i->parametros = parse_parametros_angulares(p, &i->nparametros);
    esperar(p, TOK_SETA, "antes do corpo da relação");
    i->valor = parse_expressao(p);
    consumir_separador(p);
    return i;
}

static Item *parse_incognita(Parser *p, Trecho t) {
    Item *i = item_novo(I_INCOGNITA, t);
    i->nome = esperar_ident(p, "após «incógnita»");
    esperar(p, TOK_DOIS_PONTOS, "após o nome da incógnita");
    i->tipo_declarado = parse_tipo(p);
    if (e_ident(p, "domínio") || e_ident(p, "dominio")) avancar(p);
    else falhar_descrito(p, "VIN022", "«domínio»");
    i->dominio = parse_dominio(p);
    consumir_separador(p);
    return i;
}

static Item *parse_contrato(Parser *p, Trecho t) {
    Item *i = item_novo(I_CONTRATO, t);
    i->nome = esperar_ident(p, "após «contrato»");
    char *bloco = parse_bloco(p);
    Parser sub;
    Erro suberro;
    memset(&suberro, 0, sizeof(suberro));
    if (!novo_parser(bloco, "<contrato>", &sub, &suberro)) {
        *p->erro = suberro;
        p->falhou = 1;
        return i;
    }
    int ecap = 0, gcap = 0;
    while (!no_fim(&sub) && !sub.falhou) {
        saltar_separadores(&sub);
        if (no_fim(&sub)) break;
        int exigir = e_ident(&sub, "exigir");
        int garantir = e_ident(&sub, "garantir");
        if (!exigir && !garantir) {
            falhar_descrito(&sub, "VIN022", "«exigir» ou «garantir»");
            break;
        }
        avancar(&sub);
        Expr *e = parse_expressao(&sub);
        if (exigir) {
            if (i->nexigencias == ecap) {
                ecap = ecap ? ecap * 2 : 4;
                i->exigencias = v_realloc(i->exigencias, sizeof(Expr *) * (size_t)ecap);
            }
            i->exigencias[i->nexigencias++] = e;
        } else {
            if (i->ngarantias == gcap) {
                gcap = gcap ? gcap * 2 : 4;
                i->garantias = v_realloc(i->garantias, sizeof(Expr *) * (size_t)gcap);
            }
            i->garantias[i->ngarantias++] = e;
        }
        consumir_separador(&sub);
    }
    if (sub.falhou) {
        *p->erro = suberro;
        p->falhou = 1;
    }
    return i;
}

static Item *parse_procedimento(Parser *p, Trecho t) {
    Item *i = item_novo(I_PROCEDIMENTO, t);
    i->nome = esperar_ident(p, "após «procedimento»");
    if (atual(p)->tipo == TOK_ABRE_ANGULAR) {
        i->parametros = parse_parametros_angulares(p, &i->nparametros);
    }
    if (e_ident(p, "produz")) {
        avancar(p);
        i->retorno = parse_tipo(p);
    }
    i->corpo = parse_statements_bloco(p, "<procedimento>", &i->ncorpo);
    return i;
}

static Item *parse_operacao(Parser *p, Trecho t) {
    Item *i = item_novo(I_OPERACAO, t);
    i->nome = esperar_ident(p, "após «operação»");
    if (e_ident(p, "recebe")) {
        avancar(p);
        if (atual(p)->tipo == TOK_ABRE_ANGULAR) {
            i->parametros = parse_parametros_angulares(p, &i->nparametros);
        } else if (atual(p)->tipo == TOK_IDENT) {
            Parametro pa;
            memset(&pa, 0, sizeof(pa));
            pa.nome = consumir_ident(p);
            pa.tipo = tipo_novo(TIPO_NOME);
            pa.tipo->nome = v_strdup(pa.nome);
            i->parametros = v_malloc(sizeof(Parametro));
            i->parametros[0] = pa;
            i->nparametros = 1;
        }
    }
    if (e_ident(p, "produz")) {
        avancar(p);
        i->retorno = parse_tipo(p);
    }
    i->corpo = parse_statements_bloco(p, "<operação>", &i->ncorpo);
    return i;
}

static Item *parse_servico(Parser *p, Trecho t, int interface) {
    Item *i = item_novo(interface ? I_INTERFACE : I_SERVICO, t);
    i->nome = esperar_ident(p, interface ? "após «interface»" : "após «serviço»");
    char *bloco = parse_bloco(p);
    Parser sub;
    Erro suberro;
    memset(&suberro, 0, sizeof(suberro));
    if (!novo_parser(bloco, "<serviço>", &sub, &suberro)) {
        *p->erro = suberro;
        p->falhou = 1;
        return i;
    }
    int cap = 0;
    while (!no_fim(&sub) && !sub.falhou) {
        saltar_separadores(&sub);
        if (no_fim(&sub)) break;
        Acesso a;
        memset(&a, 0, sizeof(a));
        a.trecho = trecho_atual(&sub);
        if (e_ident(&sub, "acesso")) avancar(&sub);
        a.nome = esperar_ident(&sub, "de acesso");
        if (e_ident(&sub, "recebe")) {
            avancar(&sub);
            if (atual(&sub)->tipo == TOK_ABRE_ANGULAR) {
                a.recebe = parse_parametros_angulares(&sub, &a.nrecebe);
            } else {
                Tipo *tp = parse_tipo(&sub);
                a.recebe = v_malloc(sizeof(Parametro));
                memset(&a.recebe[0], 0, sizeof(Parametro));
                a.recebe[0].nome = v_strdup("entrada");
                a.recebe[0].tipo = tp;
                a.recebe[0].trecho = a.trecho;
                a.nrecebe = 1;
            }
        }
        if (e_ident(&sub, "produz")) {
            avancar(&sub);
            a.produz = parse_tipo(&sub);
        }
        consumir_separador(&sub);
        if (i->nacessos == cap) {
            cap = cap ? cap * 2 : 4;
            i->acessos = v_realloc(i->acessos, sizeof(Acesso) * (size_t)cap);
        }
        i->acessos[i->nacessos++] = a;
    }
    if (sub.falhou) {
        *p->erro = suberro;
        p->falhou = 1;
    }
    return i;
}

static Item *parse_examinar_item(Parser *p, Trecho t) {
    Item *i = item_novo(I_EXAMINAR, t);
    i->valor = parse_expressao(p);
    char *bloco = parse_bloco(p);
    Parser sub;
    Erro suberro;
    memset(&suberro, 0, sizeof(suberro));
    if (!novo_parser(bloco, "<examinar>", &sub, &suberro)) {
        *p->erro = suberro;
        p->falhou = 1;
        return i;
    }
    parse_casos(&sub, &i->casos, &i->ncasos);
    if (sub.falhou) {
        *p->erro = suberro;
        p->falhou = 1;
    }
    return i;
}

static Item *parse_item(Parser *p) {
    Trecho t = trecho_atual(p);
    char *palavra = consumir_ident(p);
    if (!palavra) {
        falhar_descrito(p, "VIN013", "declaração");
        free(palavra);
        return NULL;
    }
    Item *item = NULL;
    if (strcmp(palavra, "fato") == 0) {
        item = item_novo(I_FATO, t);
        item->nome = esperar_ident(p, "após «fato»");
        esperar(p, TOK_IGUALDADE, "na definição de fato");
        item->valor = parse_expressao(p);
        consumir_separador(p);
    } else if (strcmp(palavra, "valor") == 0) {
        item = item_novo(I_VALOR, t);
        item->nome = esperar_ident(p, "após «valor»");
        if (atual(p)->tipo == TOK_DOIS_PONTOS) {
            avancar(p);
            item->tipo_declarado = parse_tipo(p);
        }
        esperar(p, TOK_ATRIBUICAO, "na inicialização de valor");
        item->valor = parse_expressao(p);
        consumir_separador(p);
    } else if (strcmp(palavra, "revelar") == 0) {
        item = item_novo(I_REVELAR, t);
        item->valor = parse_expressao(p);
        consumir_separador(p);
    } else if (strcmp(palavra, "entidade") == 0) {
        item = parse_entidade(p, I_ENTIDADE, t);
    } else if (strcmp(palavra, "tabela") == 0) {
        item = parse_entidade(p, I_TABELA, t);
    } else if (strcmp(palavra, "relação") == 0 || strcmp(palavra, "relacao") == 0) {
        item = parse_relacao(p, t);
    } else if (strcmp(palavra, "consultar") == 0) {
        item = item_novo(I_CONSULTAR, t);
        item->nome = esperar_ident(p, "após «consultar»");
        item->argumentos = parse_argumentos_angulares(p, &item->nargumentos);
        consumir_separador(p);
    } else if (strcmp(palavra, "incógnita") == 0 || strcmp(palavra, "incognita") == 0) {
        item = parse_incognita(p, t);
    } else if (strcmp(palavra, "contrato") == 0) {
        item = parse_contrato(p, t);
    } else if (strcmp(palavra, "procedimento") == 0) {
        item = parse_procedimento(p, t);
    } else if (strcmp(palavra, "operação") == 0 || strcmp(palavra, "operacao") == 0) {
        item = parse_operacao(p, t);
    } else if (strcmp(palavra, "procurar") == 0) {
        item = item_novo(I_PROCURAR, t);
        p->pos--;
        item->procura = parse_procura(p);
        consumir_separador(p);
    } else if (strcmp(palavra, "examinar") == 0) {
        item = parse_examinar_item(p, t);
    } else if (strcmp(palavra, "serviço") == 0 || strcmp(palavra, "servico") == 0) {
        item = parse_servico(p, t, 0);
    } else if (strcmp(palavra, "interface") == 0) {
        item = parse_servico(p, t, 1);
    } else {
        char *msg = v_formatar("declaração desconhecida «%s»", palavra);
        falhar(p, "VIN014", msg);
        free(msg);
    }
    free(palavra);
    return item;
}

int analisar_programa(const char *fonte, const char *nome, Programa *programa, Erro *erro) {
    Parser p;
    memset(&p, 0, sizeof(p));
    Token *tokens = NULL;
    int n = 0;
    if (!lexar(fonte, nome, &tokens, &n, erro)) return 0;
    p.tokens = tokens;
    p.n = n;
    p.nome = nome;
    p.erro = erro;

    int cap = 0;
    while (!no_fim(&p) && !p.falhou) {
        saltar_separadores(&p);
        if (no_fim(&p)) break;
        Item *item = parse_item(&p);
        if (!item) break;
        if (programa->nitens == cap) {
            cap = cap ? cap * 2 : 8;
            programa->itens = v_realloc(programa->itens, sizeof(Item *) * (size_t)cap);
        }
        programa->itens[programa->nitens++] = item;
    }
    if (p.falhou) return 0;
    return 1;
}
