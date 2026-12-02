/* Avaliador do Vínculo: ambiente, valores, comandos, relações e procura. */
#include "vinculo.h"

#include <ctype.h>
#include <errno.h>
#include <limits.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>

/* ------------------------------------------------------------------ */
/* Ambiente                                                            */
/* ------------------------------------------------------------------ */

typedef struct Binding {
    char *nome;
    Valor *valor;
    struct Binding *proximo;
} Binding;

typedef struct {
    Binding *globais;
    Binding *escopos[1024];
    int profundidade;
} Ambiente;

typedef struct {
    char *nome;
    Parametro *parametros;
    int nparametros;
    Expr *corpo;
} DefRelacao;

typedef struct {
    char *nome;
    Parametro *parametros;
    int nparametros;
    Stmt **corpo;
    int ncorpo;
} DefProcedimento;

typedef struct {
    char *nome;
    DominioMotor dominio;
} DefIncognita;

typedef struct {
    char *nome;
    Campo *campos;
    int ncampos;
} DefEntidade;

typedef struct {
    char *nome;
    Expr **exigencias;
    int nexigencias;
    Expr **garantias;
    int ngarantias;
} DefContrato;

struct Avaliador {
    Ambiente ambiente;
    DefRelacao *relacoes;
    int nrelacoes;
    DefProcedimento *procedimentos;
    int nprocedimentos;
    DefIncognita *incognitas;
    int nincognitas;
    DefEntidade *entidades;
    int nentidades;
    DefContrato *contratos;
    int ncontratos;
    Buf *saida;
    Erro *erro;
    int falhou;
    uint64_t transacoes_confirmadas;
    uint64_t transacoes_revertidas;
    uint64_t operacoes_externas;
    int profundidade;
    int em_transacao;
    uint64_t max_iteracoes;
    int tem_execucao_topo;
    int principal_chamado;
};

typedef struct {
    int devolver;
    Valor *valor;
} Fluxo;

static Valor *avaliar(Avaliador *a, Expr *e);
static Fluxo executar_comando(Avaliador *a, Stmt *s);
static Fluxo executar_bloco(Avaliador *a, Stmt **corpo, int n);
static Valor *chamar_procedimento(Avaliador *a, DefProcedimento *def, Valor **args, int nargs,
                                  Trecho t);
static Valor *resolver_procura(Avaliador *a, Procura *p, Trecho t);

static void eval_erro(Avaliador *a, const char *codigo, const char *mensagem, Trecho t) {
    if (a->falhou) return;
    a->falhou = 1;
    if (a->erro) erro_definir(a->erro, codigo, mensagem, t);
}

static Binding *binding_novo(const char *nome, Valor *v) {
    Binding *b = v_malloc(sizeof(Binding));
    b->nome = v_strdup(nome);
    b->valor = v;
    b->proximo = NULL;
    return b;
}

static Valor *ambiente_obter(Ambiente *amb, const char *nome) {
    for (int i = amb->profundidade - 1; i >= 0; i--) {
        for (Binding *b = amb->escopos[i]; b; b = b->proximo) {
            if (strcmp(b->nome, nome) == 0) return b->valor;
        }
    }
    for (Binding *b = amb->globais; b; b = b->proximo) {
        if (strcmp(b->nome, nome) == 0) return b->valor;
    }
    return NULL;
}

static void ambiente_definir(Ambiente *amb, const char *nome, Valor *v) {
    if (amb->profundidade > 0) {
        Binding **lista = &amb->escopos[amb->profundidade - 1];
        for (Binding *b = *lista; b; b = b->proximo) {
            if (strcmp(b->nome, nome) == 0) {
                b->valor = v;
                return;
            }
        }
        Binding *b = binding_novo(nome, v);
        b->proximo = *lista;
        *lista = b;
    } else {
        for (Binding *b = amb->globais; b; b = b->proximo) {
            if (strcmp(b->nome, nome) == 0) {
                b->valor = v;
                return;
            }
        }
        Binding *b = binding_novo(nome, v);
        b->proximo = amb->globais;
        amb->globais = b;
    }
}

static void ambiente_definir_global(Ambiente *amb, const char *nome, Valor *v) {
    for (Binding *b = amb->globais; b; b = b->proximo) {
        if (strcmp(b->nome, nome) == 0) {
            b->valor = v;
            return;
        }
    }
    Binding *b = binding_novo(nome, v);
    b->proximo = amb->globais;
    amb->globais = b;
}

static int ambiente_atribuir(Ambiente *amb, const char *nome, Valor *v) {
    for (int i = amb->profundidade - 1; i >= 0; i--) {
        for (Binding *b = amb->escopos[i]; b; b = b->proximo) {
            if (strcmp(b->nome, nome) == 0) {
                b->valor = v;
                return 1;
            }
        }
    }
    for (Binding *b = amb->globais; b; b = b->proximo) {
        if (strcmp(b->nome, nome) == 0) {
            b->valor = v;
            return 1;
        }
    }
    return 0;
}

static void ambiente_empurrar(Ambiente *amb) {
    if (amb->profundidade >= 1024) return;
    amb->escopos[amb->profundidade++] = NULL;
}

static void ambiente_soltar(Ambiente *amb) {
    if (amb->profundidade <= 0) return;
    Binding *b = amb->escopos[--amb->profundidade];
    while (b) {
        Binding *prox = b->proximo;
        free(b->nome);
        free(b);
        b = prox;
    }
}

static void ambiente_limpar(Ambiente *amb) {
    while (amb->profundidade > 0) ambiente_soltar(amb);
    Binding *b = amb->globais;
    while (b) {
        Binding *prox = b->proximo;
        free(b->nome);
        free(b);
        b = prox;
    }
    amb->globais = NULL;
}

/* ------------------------------------------------------------------ */
/* Definições                                                          */
/* ------------------------------------------------------------------ */

static DefRelacao *obter_relacao(Avaliador *a, const char *nome) {
    for (int i = 0; i < a->nrelacoes; i++) {
        if (strcmp(a->relacoes[i].nome, nome) == 0) return &a->relacoes[i];
    }
    return NULL;
}

static DefProcedimento *obter_procedimento(Avaliador *a, const char *nome) {
    for (int i = 0; i < a->nprocedimentos; i++) {
        if (strcmp(a->procedimentos[i].nome, nome) == 0) return &a->procedimentos[i];
    }
    return NULL;
}

static DefIncognita *obter_incognita(Avaliador *a, const char *nome) {
    for (int i = 0; i < a->nincognitas; i++) {
        if (strcmp(a->incognitas[i].nome, nome) == 0) return &a->incognitas[i];
    }
    return NULL;
}

static void registrar_relacao(Avaliador *a, Item *item) {
    DefRelacao *d = obter_relacao(a, item->nome);
    if (!d) {
        a->relacoes = v_realloc(a->relacoes, sizeof(DefRelacao) * (size_t)(a->nrelacoes + 1));
        d = &a->relacoes[a->nrelacoes++];
    }
    d->nome = v_strdup(item->nome);
    d->parametros = item->parametros;
    d->nparametros = item->nparametros;
    d->corpo = item->valor;
}

static void registrar_procedimento(Avaliador *a, Item *item) {
    DefProcedimento *d = obter_procedimento(a, item->nome);
    if (!d) {
        a->procedimentos = v_realloc(a->procedimentos,
                                     sizeof(DefProcedimento) * (size_t)(a->nprocedimentos + 1));
        d = &a->procedimentos[a->nprocedimentos++];
    }
    d->nome = v_strdup(item->nome);
    d->parametros = item->parametros;
    d->nparametros = item->nparametros;
    d->corpo = item->corpo;
    d->ncorpo = item->ncorpo;
}

static void registrar_incognita(Avaliador *a, const char *nome, DominioMotor d) {
    DefIncognita *x = obter_incognita(a, nome);
    if (!x) {
        a->incognitas = v_realloc(a->incognitas,
                                  sizeof(DefIncognita) * (size_t)(a->nincognitas + 1));
        x = &a->incognitas[a->nincognitas++];
    }
    x->nome = v_strdup(nome);
    x->dominio = d;
}

/* ------------------------------------------------------------------ */
/* Saída e utilitários de texto                                        */
/* ------------------------------------------------------------------ */

static void emitir(Avaliador *a, const char *texto) {
    if (a->saida) buf_adicionar(a->saida, texto);
}

static void emitir_linha(Avaliador *a, const char *texto) {
    emitir(a, texto);
    emitir(a, "\n");
}

static char *normalizar_estado(const char *s) {
    Buf b;
    buf_iniciar(&b);
    for (const unsigned char *p = (const unsigned char *)s; *p; p++) {
        unsigned char c = *p;
        if (c >= 'A' && c <= 'Z') c = (unsigned char)(c - 'A' + 'a');
        if (c == 0xC3) {
            /* Remove acentos portugueses codificados em dois bytes. */
            p++;
            if (!*p) break;
            switch (*p) {
                case 0xA1: case 0xA0: case 0xA2: case 0xA3: buf_adicionar_char(&b, 'a'); break;
                case 0xA9: case 0xA8: case 0xAA: case 0xAB: buf_adicionar_char(&b, 'e'); break;
                case 0xAD: case 0xAC: case 0xAE: case 0xAF: buf_adicionar_char(&b, 'i'); break;
                case 0xB3: case 0xB2: case 0xB4: case 0xB5: buf_adicionar_char(&b, 'o'); break;
                case 0xBA: case 0xB9: case 0xBB: case 0xBC: buf_adicionar_char(&b, 'u'); break;
                case 0xA7: buf_adicionar_char(&b, 'c'); break;
                default: buf_adicionar_char(&b, (char)*p); break;
            }
        } else {
            buf_adicionar_char(&b, (char)c);
        }
    }
    return buf_terminar(&b);
}

/* ------------------------------------------------------------------ */
/* Construção de listas auxiliares                                     */
/* ------------------------------------------------------------------ */

/* ------------------------------------------------------------------ */
/* Linearização                                                        */
/* ------------------------------------------------------------------ */

typedef struct {
    Termo *termos;
    int n;
    int capacidade;
    int64_t constante;
} Linear;

static void linear_termo(Linear *l, int64_t var, int64_t coef) {
    for (int i = 0; i < l->n; i++) {
        if (l->termos[i].variavel == var) {
            l->termos[i].coeficiente += coef;
            return;
        }
    }
    if (l->n == l->capacidade) {
        l->capacidade = l->capacidade ? l->capacidade * 2 : 4;
        l->termos = v_realloc(l->termos, sizeof(Termo) * (size_t)l->capacidade);
    }
    l->termos[l->n].variavel = var;
    l->termos[l->n].coeficiente = coef;
    l->n++;
}

static void linear_somar(Linear *destino, const Linear *outro, int64_t sinal) {
    for (int i = 0; i < outro->n; i++) {
        linear_termo(destino, outro->termos[i].variavel, outro->termos[i].coeficiente * sinal);
    }
    destino->constante += outro->constante * sinal;
}

static void linear_multiplicar(Linear *l, int64_t k) {
    for (int i = 0; i < l->n; i++) l->termos[i].coeficiente *= k;
    l->constante *= k;
}

static int achar_id(Procura *p, const char *nome) {
    for (int i = 0; i < p->nvariaveis; i++) {
        if (strcmp(p->variaveis[i], nome) == 0) return i;
    }
    return -1;
}

static int linearizar(Avaliador *a, Expr *e, Procura *p, Linear *saida, char **motivo) {
    memset(saida, 0, sizeof(*saida));
    switch (e->tipo) {
        case E_INTEIRO:
            saida->constante = e->u.inteiro;
            return 1;
        case E_DECIMAL:
            if (e->u.decimal % (Decimal)ESCALA_DECIMAL != 0) {
                *motivo = v_strdup("valor decimal não inteiro");
                return 0;
            }
            saida->constante = (int64_t)(e->u.decimal / (Decimal)ESCALA_DECIMAL);
            return 1;
        case E_VARIAVEL: {
            int id = achar_id(p, e->u.nome);
            if (id >= 0) {
                linear_termo(saida, id, 1);
                return 1;
            }
            Valor *v = ambiente_obter(&a->ambiente, e->u.nome);
            if (!v) {
                *motivo = v_formatar("variável «%s» desconhecida", e->u.nome);
                return 0;
            }
            int64_t i;
            if (!valor_para_inteiro(v, &i)) {
                *motivo = v_formatar("«%s» não é Inteiro", e->u.nome);
                return 0;
            }
            saida->constante = i;
            return 1;
        }
        case E_MEMBRO: {
            if (e->u.membro.objeto->tipo != E_VARIAVEL) {
                *motivo = v_strdup("membro de expressão não resolvida");
                return 0;
            }
            Valor *v = ambiente_obter(&a->ambiente, e->u.membro.objeto->u.nome);
            if (!v) {
                *motivo = v_formatar("«%s» desconhecido", e->u.membro.objeto->u.nome);
                return 0;
            }
            Valor *campo = valor_mapa_obter(v, e->u.membro.campo);
            if (!campo) {
                *motivo = v_formatar("campo «%s» ausente", e->u.membro.campo);
                return 0;
            }
            int64_t i;
            if (!valor_para_inteiro(campo, &i)) {
                *motivo = v_strdup("campo não inteiro");
                return 0;
            }
            saida->constante = i;
            return 1;
        }
        case E_UNARIO:
            if (e->u.unario.operador == OPU_NEGACAO) {
                Linear interno;
                if (!linearizar(a, e->u.unario.operando, p, &interno, motivo)) return 0;
                linear_multiplicar(&interno, -1);
                *saida = interno;
                return 1;
            }
            *motivo = v_strdup("expressão não linear");
            return 0;
        case E_BINARIO: {
            Linear esq, dir;
            if (!linearizar(a, e->u.binario.esquerda, p, &esq, motivo)) return 0;
            if (!linearizar(a, e->u.binario.direita, p, &dir, motivo)) return 0;
            switch (e->u.binario.operador) {
                case OP_SOMA:
                    linear_somar(&esq, &dir, 1);
                    *saida = esq;
                    return 1;
                case OP_SUBTRACAO:
                    linear_somar(&esq, &dir, -1);
                    *saida = esq;
                    return 1;
                case OP_MULTIPLICACAO:
                    if (esq.n == 0) {
                        linear_multiplicar(&dir, esq.constante);
                        *saida = dir;
                        return 1;
                    }
                    if (dir.n == 0) {
                        linear_multiplicar(&esq, dir.constante);
                        *saida = esq;
                        return 1;
                    }
                    *motivo = v_strdup("produto de duas incógnitas é não linear");
                    return 0;
                case OP_DIVISAO:
                    if (dir.n != 0 || dir.constante == 0) {
                        *motivo = v_strdup("divisão por expressão ou zero");
                        return 0;
                    }
                    if (esq.constante % dir.constante != 0) {
                        *motivo = v_strdup("divisão não exata");
                        return 0;
                    }
                    for (int i = 0; i < esq.n; i++) {
                        if (esq.termos[i].coeficiente % dir.constante != 0) {
                            *motivo = v_strdup("divisão não exata");
                            return 0;
                        }
                    }
                    linear_multiplicar(&esq, 1);
                    esq.constante /= dir.constante;
                    for (int i = 0; i < esq.n; i++) esq.termos[i].coeficiente /= dir.constante;
                    *saida = esq;
                    return 1;
                default:
                    *motivo = v_strdup("operador não é linear");
                    return 0;
            }
        }
        default:
            *motivo = v_strdup("expressão não linear");
            return 0;
    }
}

/* ------------------------------------------------------------------ */
/* Domínios                                                            */
/* ------------------------------------------------------------------ */

static DominioMotor avaliar_dominio(Avaliador *a, DominioAst *d, Trecho t) {
    if (d->tipo == DOM_INTERVALO) {
        Valor *min = avaliar(a, d->minimo);
        if (!min || a->falhou) return dominio_motor_intervalo(0, 0);
        Valor *max = avaliar(a, d->maximo);
        if (!max || a->falhou) return dominio_motor_intervalo(0, 0);
        int64_t lo, hi;
        if (!valor_para_inteiro(min, &lo)) {
            eval_erro(a, "VIN143", "limite mínimo do domínio deve ser Inteiro", t);
            return dominio_motor_intervalo(0, 0);
        }
        if (!valor_para_inteiro(max, &hi)) {
            eval_erro(a, "VIN144", "limite máximo do domínio deve ser Inteiro", t);
            return dominio_motor_intervalo(0, 0);
        }
        return dominio_motor_intervalo(lo, hi);
    }
    int64_t *vals = v_malloc(sizeof(int64_t) * (size_t)(d->nvalores ? d->nvalores : 1));
    int n = 0;
    for (int i = 0; i < d->nvalores; i++) {
        Valor *v = avaliar(a, d->valores[i]);
        if (!v || a->falhou) break;
        int64_t inteiro;
        if (!valor_para_inteiro(v, &inteiro)) {
            eval_erro(a, "VIN145", "valor de domínio deve ser Inteiro", t);
            break;
        }
        vals[n++] = inteiro;
    }
    DominioMotor dom = dominio_motor_conjunto(vals, n);
    free(vals);
    return dom;
}

/* ------------------------------------------------------------------ */
/* Avaliação de expressões                                             */
/* ------------------------------------------------------------------ */

static int64_t potencia_inteira(int64_t base, int64_t exp, int *ok) {
    if (exp < 0) {
        *ok = 0;
        return 0;
    }
    int64_t r = 1;
    while (exp > 0) {
        if (exp & 1) {
            if (__builtin_mul_overflow(r, base, &r)) {
                *ok = 0;
                return 0;
            }
        }
        exp >>= 1;
        if (exp) {
            if (__builtin_mul_overflow(base, base, &base)) {
                *ok = 0;
                return 0;
            }
        }
    }
    *ok = 1;
    return r;
}

static Valor *avaliar_binario(Avaliador *a, Expr *e) {
    OperadorBinario op = e->u.binario.operador;
    Trecho t = e->trecho;
    if (op == OP_E || op == OP_OU) {
        Valor *esq = avaliar(a, e->u.binario.esquerda);
        if (!esq || a->falhou) return NULL;
        int logico;
        if (!valor_para_logico(esq, &logico)) {
            eval_erro(a, "VIN103", "operando lógico inválido", t);
            return NULL;
        }
        if (op == OP_E && !logico) return valor_novo_logico(0);
        if (op == OP_OU && logico) return valor_novo_logico(1);
        Valor *dir = avaliar(a, e->u.binario.direita);
        if (!dir || a->falhou) return NULL;
        int dlogico;
        if (!valor_para_logico(dir, &dlogico)) {
            eval_erro(a, "VIN103", "operando lógico inválido", t);
            return NULL;
        }
        return valor_novo_logico(dlogico);
    }
    Valor *esq = avaliar(a, e->u.binario.esquerda);
    if (!esq || a->falhou) return NULL;
    Valor *dir = avaliar(a, e->u.binario.direita);
    if (!dir || a->falhou) return NULL;

    if (op == OP_IGUAL) return valor_novo_logico(valor_igual(esq, dir));
    if (op == OP_DIFERENTE) return valor_novo_logico(!valor_igual(esq, dir));

    if (op == OP_MENOR || op == OP_MENOR_IGUAL || op == OP_MAIOR || op == OP_MAIOR_IGUAL) {
        int64_t cmp;
        if (!valor_comparar(esq, dir, &cmp)) {
            char *msg = v_formatar("não é possível comparar %s com %s",
                                   valor_tipo_nome(esq), valor_tipo_nome(dir));
            eval_erro(a, "VIN110", msg, t);
            free(msg);
            return NULL;
        }
        int r = op == OP_MENOR ? cmp < 0 : op == OP_MENOR_IGUAL ? cmp <= 0
              : op == OP_MAIOR ? cmp > 0 : cmp >= 0;
        return valor_novo_logico(r);
    }

    if (op == OP_SOMA && esq->tipo == V_TEXTO && dir->tipo == V_TEXTO) {
        char *s = v_formatar("%s%s", esq->u.texto, dir->u.texto);
        return valor_novo_texto(s);
    }
    if (op == OP_SOMA && esq->tipo == V_LISTA && dir->tipo == V_LISTA) {
        int n = esq->u.lista.n + dir->u.lista.n;
        Valor **itens = v_malloc(sizeof(Valor *) * (size_t)(n ? n : 1));
        for (int i = 0; i < esq->u.lista.n; i++) itens[i] = esq->u.lista.itens[i];
        for (int i = 0; i < dir->u.lista.n; i++) itens[esq->u.lista.n + i] = dir->u.lista.itens[i];
        return valor_novo_lista(itens, n, 0);
    }

    Decimal da, db;
    if ((esq->tipo == V_DECIMAL || dir->tipo == V_DECIMAL) &&
        valor_para_decimal(esq, &da) && valor_para_decimal(dir, &db)) {
        Decimal r = 0;
        int ok = 1;
        switch (op) {
            case OP_SOMA: ok = decimal_somar(da, db, &r); break;
            case OP_SUBTRACAO: ok = decimal_subtrair(da, db, &r); break;
            case OP_MULTIPLICACAO: ok = decimal_multiplicar(da, db, &r); break;
            case OP_DIVISAO: ok = decimal_dividir(da, db, &r); break;
            case OP_RESTO: {
                Decimal qi;
                if (!decimal_dividir(da, db, &qi)) {
                    ok = 0;
                    break;
                }
                Decimal truncado = qi / (Decimal)ESCALA_DECIMAL * (Decimal)ESCALA_DECIMAL;
                Decimal produto;
                if (!decimal_multiplicar(truncado, db, &produto)) {
                    ok = 0;
                    break;
                }
                ok = decimal_subtrair(da, produto, &r);
                break;
            }
            case OP_POTENCIA: {
                int64_t exp = (int64_t)(db / (Decimal)ESCALA_DECIMAL);
                if (exp < 0) {
                    ok = 0;
                    break;
                }
                r = DECIMAL_UM;
                for (int64_t i = 0; i < exp; i++) {
                    if (!decimal_multiplicar(r, da, &r)) {
                        ok = 0;
                        break;
                    }
                }
                break;
            }
            default: ok = 0; break;
        }
        if (!ok) {
            eval_erro(a, "VIN111", "aritmética decimal inválida", t);
            return NULL;
        }
        return valor_novo_decimal(r);
    }

    if (esq->tipo == V_REAL && dir->tipo == V_REAL) {
        double x = esq->u.real, y = dir->u.real, r = 0;
        int ok = 1;
        switch (op) {
            case OP_SOMA: r = x + y; break;
            case OP_SUBTRACAO: r = x - y; break;
            case OP_MULTIPLICACAO: r = x * y; break;
            case OP_DIVISAO: if (y == 0) ok = 0; else r = x / y; break;
            case OP_RESTO: if (y == 0) ok = 0; else r = fmod(x, y); break;
            case OP_POTENCIA: r = __builtin_pow(x, y); break;
            default: ok = 0; break;
        }
        if (!ok) {
            eval_erro(a, "VIN113", "operação real inválida", t);
            return NULL;
        }
        return valor_novo_real(r);
    }

    if (esq->tipo == V_INTEIRO && dir->tipo == V_INTEIRO) {
        int64_t x = esq->u.inteiro, y = dir->u.inteiro, r = 0;
        int ok = 1;
        switch (op) {
            case OP_SOMA:
                ok = !__builtin_add_overflow(x, y, &r);
                break;
            case OP_SUBTRACAO:
                ok = !__builtin_sub_overflow(x, y, &r);
                break;
            case OP_MULTIPLICACAO:
                ok = !__builtin_mul_overflow(x, y, &r);
                break;
            case OP_DIVISAO:
                if (y == 0) {
                    eval_erro(a, "VIN113", "divisão inteira por zero", t);
                    return NULL;
                }
                if (x == INT64_MIN && y == -1) ok = 0;
                else r = x / y;
                break;
            case OP_RESTO:
                if (y == 0) {
                    eval_erro(a, "VIN113", "resto por zero", t);
                    return NULL;
                }
                if (x == INT64_MIN && y == -1) ok = 0;
                else r = x % y;
                break;
            case OP_POTENCIA:
                r = potencia_inteira(x, y, &ok);
                if (!ok && y >= 0) {
                    eval_erro(a, "VIN115", "transbordamento aritmético inteiro", t);
                    return NULL;
                }
                if (!ok && y < 0) {
                    eval_erro(a, "VIN114", "expoente negativo em Inteiro", t);
                    return NULL;
                }
                break;
            default: ok = 0; break;
        }
        if (!ok) {
            eval_erro(a, "VIN115", "transbordamento aritmético inteiro", t);
            return NULL;
        }
        return valor_novo_inteiro(r);
    }

    {
        char *msg = v_formatar("operador inválido entre %s e %s",
                               valor_tipo_nome(esq), valor_tipo_nome(dir));
        eval_erro(a, "VIN116", msg, t);
        free(msg);
    }
    return NULL;
}

static Valor *avaliar_membro(Avaliador *a, Expr *e) {
    Valor *objeto = avaliar(a, e->u.membro.objeto);
    if (!objeto || a->falhou) return NULL;
    const char *campo = e->u.membro.campo;
    if (objeto->tipo == V_REGISTRO || objeto->tipo == V_MAPA) {
        Valor *v = valor_mapa_obter(objeto, campo);
        if (!v) {
            char *msg = v_formatar("campo «%s» inexistente", campo);
            eval_erro(a, "VIN107", msg, e->trecho);
            free(msg);
            return NULL;
        }
        return v;
    }
    if ((objeto->tipo == V_LISTA || objeto->tipo == V_TUPLA) &&
        strcmp(campo, "comprimento") == 0) {
        return valor_novo_inteiro(objeto->u.lista.n);
    }
    if (objeto->tipo == V_TEXTO && strcmp(campo, "comprimento") == 0) {
        return valor_novo_inteiro(utf8_contar(objeto->u.texto));
    }
    if (objeto->tipo == V_RESOLUCAO) {
        Relatorio *r = (Relatorio *)objeto->u.resolucao;
        if (strcmp(campo, "estado") == 0) return valor_novo_texto(estado_rotulo(r->estado));
        if (strcmp(campo, "solução") == 0 || strcmp(campo, "solucao") == 0) {
            Valor *reg = valor_novo_registro();
            if (r->solucao) {
                for (int i = 0; i < r->solucao->n; i++) {
                    valor_mapa_definir(reg, r->solucao->nomes[i],
                                       valor_novo_inteiro(r->solucao->valores[i]));
                }
            }
            return reg;
        }
        if (strcmp(campo, "objetivos") == 0 || strcmp(campo, "objectivos") == 0) {
            int n = r->solucao ? r->solucao->nobjetivos : 0;
            Valor **itens = v_malloc(sizeof(Valor *) * (size_t)(n ? n : 1));
            for (int i = 0; i < n; i++) itens[i] = valor_novo_inteiro(r->solucao->objetivos[i]);
            return valor_novo_lista(itens, n, 0);
        }
        if (strcmp(campo, "motivo") == 0) {
            if (!r->tem_conflito || r->conflito.n == 0) return valor_novo_texto("sem conflito");
            Buf b;
            buf_iniciar(&b);
            for (int i = 0; i < r->conflito.n; i++) {
                if (i) buf_adicionar(&b, "; ");
                buf_adicionar(&b, r->conflito.motivos[i]);
            }
            return valor_novo_texto(buf_terminar(&b));
        }
        if (strcmp(campo, "prova_otimalidade") == 0 || strcmp(campo, "prova") == 0 ||
            strcmp(campo, "prova_de_otimalidade") == 0) {
            return valor_novo_logico(r->prova_otimalidade);
        }
        if (strcmp(campo, "soluções") == 0 || strcmp(campo, "solucoes") == 0) {
            Valor **itens = v_malloc(sizeof(Valor *) * (size_t)(r->nsolucoes ? r->nsolucoes : 1));
            for (int i = 0; i < r->nsolucoes; i++) {
                Valor *reg = valor_novo_registro();
                for (int k = 0; k < r->solucoes[i].n; k++) {
                    valor_mapa_definir(reg, r->solucoes[i].nomes[k],
                                       valor_novo_inteiro(r->solucoes[i].valores[k]));
                }
                itens[i] = reg;
            }
            return valor_novo_lista(itens, r->nsolucoes, 0);
        }
        if (strcmp(campo, "estatísticas") == 0 || strcmp(campo, "estatisticas") == 0) {
            Valor *reg = valor_novo_registro();
            valor_mapa_definir(reg, "nós", valor_novo_inteiro((int64_t)r->estatisticas.nos));
            valor_mapa_definir(reg, "propagações",
                               valor_novo_inteiro((int64_t)r->estatisticas.propagacoes));
            valor_mapa_definir(reg, "retrocessos",
                               valor_novo_inteiro((int64_t)r->estatisticas.retrocessos));
            valor_mapa_definir(reg, "soluções",
                               valor_novo_inteiro((int64_t)r->estatisticas.solucoes_encontradas));
            valor_mapa_definir(reg, "tempo_ms", valor_novo_inteiro(r->estatisticas.tempo_ms));
            return reg;
        }
        char *msg = v_formatar("membro «%s» inválido em resultado", campo);
        eval_erro(a, "VIN108", msg, e->trecho);
        free(msg);
        return NULL;
    }
    char *msg = v_formatar("%s não possui membro «%s»", valor_tipo_nome(objeto), campo);
    eval_erro(a, "VIN109", msg, e->trecho);
    free(msg);
    return NULL;
}

/* ------------------------------------------------------------------ */
/* Funções internas                                                    */
/* ------------------------------------------------------------------ */

static int exigir_args(Avaliador *a, const char *nome, Valor **args, int n, int esperado,
                       Trecho t) {
    if (n == esperado) return 1;
    char *msg = v_formatar("«%s» espera %d argumentos, recebeu %d", nome, esperado, n);
    eval_erro(a, "VIN154", msg, t);
    free(msg);
    return 0;
}

static Valor *indice_lista(Avaliador *a, Valor *objeto, Valor *indice, Trecho t) {
    int64_t i;
    if (!valor_para_inteiro(indice, &i)) {
        eval_erro(a, "VIN156", "índice deve ser Inteiro", t);
        return NULL;
    }
    if (objeto->tipo == V_LISTA || objeto->tipo == V_TUPLA) {
        int n = objeto->u.lista.n;
        if (i < 0) i += n;
        if (i < 0 || i >= n) {
            eval_erro(a, "VIN157", "índice fora da lista", t);
            return NULL;
        }
        return objeto->u.lista.itens[i];
    }
    if (objeto->tipo == V_TEXTO) {
        int n = utf8_contar(objeto->u.texto);
        if (i < 0) i += n;
        if (i < 0 || i >= n) {
            eval_erro(a, "VIN157", "índice fora do texto", t);
            return NULL;
        }
        size_t pos = 0;
        char tmp[8];
        for (int k = 0; k <= i; k++) utf8_proximo(objeto->u.texto, &pos, tmp, sizeof(tmp));
        return valor_novo_caractere(tmp);
    }
    eval_erro(a, "VIN158", "índice exige Lista, Tupla ou Texto", t);
    return NULL;
}

static Valor *chamar_builtin(Avaliador *a, const char *nome, Valor **args, int n, Trecho t,
                             int *encontrado) {
    *encontrado = 1;
    if (strcmp(nome, "índice") == 0) {
        if (!exigir_args(a, nome, args, n, 2, t)) return NULL;
        return indice_lista(a, args[0], args[1], t);
    }
    if (strcmp(nome, "argumento_inteiro") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        int64_t idx;
        if (!valor_para_inteiro(args[0], &idx)) {
            eval_erro(a, "VIN155", "índice de argumento deve ser Inteiro", t);
            return NULL;
        }
        char chave[64];
        snprintf(chave, sizeof(chave), "VINCULO_ARG_%lld", (long long)idx);
        const char *v = getenv(chave);
        return valor_novo_inteiro(v ? strtoll(v, NULL, 10) : 0);
    }
    if (strcmp(nome, "comprimento") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        switch (args[0]->tipo) {
            case V_TEXTO: return valor_novo_inteiro(utf8_contar(args[0]->u.texto));
            case V_LISTA:
            case V_TUPLA: return valor_novo_inteiro(args[0]->u.lista.n);
            case V_MAPA: return valor_novo_inteiro(args[0]->u.mapa.n);
            default:
                eval_erro(a, "VIN119", "comprimento exige Texto, Lista ou Mapa", t);
                return NULL;
        }
    }
    if (strcmp(nome, "soma") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        if (args[0]->tipo != V_LISTA && args[0]->tipo != V_TUPLA) {
            eval_erro(a, "VIN120", "soma exige Lista", t);
            return NULL;
        }
        int todos_inteiros = 1;
        for (int i = 0; i < args[0]->u.lista.n; i++) {
            if (args[0]->u.lista.itens[i]->tipo != V_INTEIRO) todos_inteiros = 0;
        }
        if (todos_inteiros) {
            int64_t total = 0;
            for (int i = 0; i < args[0]->u.lista.n; i++) {
                if (__builtin_add_overflow(total, args[0]->u.lista.itens[i]->u.inteiro, &total)) {
                    eval_erro(a, "VIN115", "transbordamento em soma", t);
                    return NULL;
                }
            }
            return valor_novo_inteiro(total);
        }
        Decimal total = DECIMAL_ZERO;
        for (int i = 0; i < args[0]->u.lista.n; i++) {
            Decimal d;
            if (!valor_para_decimal(args[0]->u.lista.itens[i], &d)) {
                eval_erro(a, "VIN121", "soma contém valor não numérico", t);
                return NULL;
            }
            if (!decimal_somar(total, d, &total)) {
                eval_erro(a, "VIN111", "transbordamento decimal", t);
                return NULL;
            }
        }
        return valor_novo_decimal(total);
    }
    if (strcmp(nome, "média") == 0 || strcmp(nome, "media") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        if (args[0]->tipo != V_LISTA && args[0]->tipo != V_TUPLA) {
            eval_erro(a, "VIN120", "média exige Lista", t);
            return NULL;
        }
        int len = args[0]->u.lista.n;
        if (len == 0) {
            eval_erro(a, "VIN122", "média de lista vazia", t);
            return NULL;
        }
        Decimal total = DECIMAL_ZERO;
        for (int i = 0; i < len; i++) {
            Decimal d;
            if (!valor_para_decimal(args[0]->u.lista.itens[i], &d)) {
                eval_erro(a, "VIN121", "média contém valor não numérico", t);
                return NULL;
            }
            if (!decimal_somar(total, d, &total)) {
                eval_erro(a, "VIN111", "transbordamento decimal", t);
                return NULL;
            }
        }
        Decimal r;
        if (!decimal_dividir(total, (Decimal)len * (Decimal)ESCALA_DECIMAL, &r)) {
            eval_erro(a, "VIN111", "divisão decimal inválida", t);
            return NULL;
        }
        return valor_novo_decimal(r);
    }
    if (strcmp(nome, "mínimo") == 0 || strcmp(nome, "minimo") == 0 ||
        strcmp(nome, "máximo") == 0 || strcmp(nome, "maximo") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        if (args[0]->tipo != V_LISTA && args[0]->tipo != V_TUPLA) {
            eval_erro(a, "VIN123", "mínimo/máximo exige Lista", t);
            return NULL;
        }
        if (args[0]->u.lista.n == 0) {
            eval_erro(a, "VIN124", "lista vazia em mínimo/máximo", t);
            return NULL;
        }
        int quer_min = strncmp(nome, "mín", 3) == 0 || strncmp(nome, "min", 3) == 0;
        Valor *atual = args[0]->u.lista.itens[0];
        for (int i = 1; i < args[0]->u.lista.n; i++) {
            int64_t cmp;
            if (!valor_comparar(args[0]->u.lista.itens[i], atual, &cmp)) {
                eval_erro(a, "VIN110", "valores não comparáveis", t);
                return NULL;
            }
            if ((quer_min && cmp < 0) || (!quer_min && cmp > 0)) atual = args[0]->u.lista.itens[i];
        }
        return atual;
    }
    if (strcmp(nome, "abs") == 0 || strcmp(nome, "absoluto") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        switch (args[0]->tipo) {
            case V_INTEIRO: {
                int64_t v = args[0]->u.inteiro;
                if (v == INT64_MIN) return valor_novo_inteiro(INT64_MAX);
                return valor_novo_inteiro(v < 0 ? -v : v);
            }
            case V_DECIMAL:
                return valor_novo_decimal(args[0]->u.decimal < 0 ? -args[0]->u.decimal
                                                                 : args[0]->u.decimal);
            case V_REAL:
                return valor_novo_real(args[0]->u.real < 0 ? -args[0]->u.real : args[0]->u.real);
            default:
                eval_erro(a, "VIN125", "abs exige número", t);
                return NULL;
        }
    }
    if (strcmp(nome, "arredondar") == 0) {
        if (!exigir_args(a, nome, args, n, 2, t)) return NULL;
        int64_t casas;
        if (!valor_para_inteiro(args[1], &casas)) {
            eval_erro(a, "VIN126", "casas devem ser Inteiro", t);
            return NULL;
        }
        if (args[0]->tipo == V_DECIMAL) {
            return valor_novo_decimal(decimal_arredondar(args[0]->u.decimal, (int)casas));
        }
        if (args[0]->tipo == V_INTEIRO) return args[0];
        eval_erro(a, "VIN127", "arredondar exige Decimal", t);
        return NULL;
    }
    if (strcmp(nome, "texto") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        return valor_novo_texto(valor_exibir(args[0]));
    }
    if (strcmp(nome, "inteiro") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        switch (args[0]->tipo) {
            case V_INTEIRO: return args[0];
            case V_DECIMAL: return valor_novo_inteiro((int64_t)(args[0]->u.decimal / (Decimal)ESCALA_DECIMAL));
            case V_REAL: return valor_novo_inteiro((int64_t)args[0]->u.real);
            case V_TEXTO: {
                char *fim = NULL;
                errno = 0;
                long long v = strtoll(args[0]->u.texto, &fim, 10);
                while (fim && *fim && isspace((unsigned char)*fim)) fim++;
                if (errno == ERANGE || !fim || *fim != '\0' || fim == args[0]->u.texto) {
                    eval_erro(a, "VIN128", "texto não é inteiro válido", t);
                    return NULL;
                }
                return valor_novo_inteiro((int64_t)v);
            }
            default:
                eval_erro(a, "VIN129", "conversão para Inteiro inválida", t);
                return NULL;
        }
    }
    if (strcmp(nome, "decimal") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        if (args[0]->tipo == V_DECIMAL) return args[0];
        if (args[0]->tipo == V_INTEIRO) {
            Decimal d;
            if (!valor_para_decimal(args[0], &d)) {
                eval_erro(a, "VIN130", "transbordamento na conversão decimal", t);
                return NULL;
            }
            return valor_novo_decimal(d);
        }
        if (args[0]->tipo == V_TEXTO) {
            Decimal d;
            if (!decimal_parse(args[0]->u.texto, &d)) {
                eval_erro(a, "VIN130", "texto não é decimal válido", t);
                return NULL;
            }
            return valor_novo_decimal(d);
        }
        eval_erro(a, "VIN129", "conversão para Decimal inválida", t);
        return NULL;
    }
    if (strcmp(nome, "real") == 0) {
        if (!exigir_args(a, nome, args, n, 1, t)) return NULL;
        double r;
        if (!valor_para_real(args[0], &r)) {
            eval_erro(a, "VIN129", "conversão para Real inválida", t);
            return NULL;
        }
        return valor_novo_real(r);
    }
    if (strcmp(nome, "conjunto") == 0) {
        Valor **itens = v_malloc(sizeof(Valor *) * (size_t)(n ? n : 1));
        int m = 0;
        for (int i = 0; i < n; i++) {
            int existe = 0;
            for (int k = 0; k < m; k++) {
                if (valor_igual(itens[k], args[i])) {
                    existe = 1;
                    break;
                }
            }
            if (!existe) itens[m++] = args[i];
        }
        return valor_novo_lista(itens, m, 0);
    }
    if (strcmp(nome, "contém") == 0 || strcmp(nome, "contem") == 0) {
        if (!exigir_args(a, nome, args, n, 2, t)) return NULL;
        if (args[0]->tipo == V_LISTA || args[0]->tipo == V_TUPLA) {
            for (int i = 0; i < args[0]->u.lista.n; i++) {
                if (valor_igual(args[0]->u.lista.itens[i], args[1])) return valor_novo_logico(1);
            }
            return valor_novo_logico(0);
        }
        if (args[0]->tipo == V_TEXTO) {
            char *sub = valor_exibir(args[1]);
            return valor_novo_logico(strstr(args[0]->u.texto, sub) != NULL);
        }
        eval_erro(a, "VIN131", "contém exige Lista ou Texto", t);
        return NULL;
    }
    if (strcmp(nome, "todos_diferentes") == 0 || strcmp(nome, "todosDiferentes") == 0) {
        eval_erro(a, "VIN117", "«todos_diferentes» só é válido em restrições", t);
        return NULL;
    }
    *encontrado = 0;
    return NULL;
}

/* ------------------------------------------------------------------ */
/* Relações                                                            */
/* ------------------------------------------------------------------ */

typedef struct {
    int desconhecida;
    char *nome;
    Valor *valor;
} ArgConsulta;

static void coletar_variaveis(Expr *e, char ***nomes, int *n, int *cap) {
    if (!e) return;
    switch (e->tipo) {
        case E_VARIAVEL: {
            for (int i = 0; i < *n; i++) {
                if (strcmp((*nomes)[i], e->u.nome) == 0) return;
            }
            if (*n == *cap) {
                *cap = *cap ? *cap * 2 : 8;
                *nomes = v_realloc(*nomes, sizeof(char *) * (size_t)*cap);
            }
            (*nomes)[(*n)++] = e->u.nome;
            break;
        }
        case E_BINARIO:
            coletar_variaveis(e->u.binario.esquerda, nomes, n, cap);
            coletar_variaveis(e->u.binario.direita, nomes, n, cap);
            break;
        case E_UNARIO:
            coletar_variaveis(e->u.unario.operando, nomes, n, cap);
            break;
        case E_MEMBRO:
            coletar_variaveis(e->u.membro.objeto, nomes, n, cap);
            break;
        case E_CHAMADA:
            coletar_variaveis(e->u.chamada.funcao, nomes, n, cap);
            for (int i = 0; i < e->u.chamada.n; i++) {
                coletar_variaveis(e->u.chamada.argumentos[i], nomes, n, cap);
            }
            break;
        case E_LISTA:
        case E_TUPLA:
            for (int i = 0; i < e->u.lista.n; i++) {
                coletar_variaveis(e->u.lista.itens[i], nomes, n, cap);
            }
            break;
        default:
            break;
    }
}

static int comparar_texto_ptr(const void *a, const void *b) {
    const char *x = *(const char *const *)a;
    const char *y = *(const char *const *)b;
    return strcmp(x, y);
}

static Valor *executar_consulta(Avaliador *a, const char *nome, ArgConsulta *args, int nargs,
                                Trecho t) {
    DefRelacao *def = obter_relacao(a, nome);
    if (!def) {
        char *msg = v_formatar("relação «%s» não definida", nome);
        eval_erro(a, "VIN150", msg, t);
        free(msg);
        return NULL;
    }
    if (def->nparametros != nargs) {
        char *msg = v_formatar("«%s» espera %d argumentos, recebeu %d",
                               nome, def->nparametros, nargs);
        eval_erro(a, "VIN151", msg, t);
        free(msg);
        return NULL;
    }
    Expr *corpo = def->corpo;
    if (corpo->tipo != E_BINARIO || corpo->u.binario.operador != OP_IGUAL) {
        eval_erro(a, "VIN152", "consulta relacional composta ainda não executada; "
                               "use igualdade aritmética", t);
        return NULL;
    }
    Expr *esq = corpo->u.binario.esquerda;
    Expr *dir = corpo->u.binario.direita;

    /* Contexto das variáveis ligadas. */
    ambiente_empurrar(&a->ambiente);
    for (int i = 0; i < nargs; i++) {
        if (!args[i].desconhecida) ambiente_definir(&a->ambiente, def->parametros[i].nome, args[i].valor);
    }

    char **incognitas = NULL;
    int ninc = 0, capinc = 0;
    for (int i = 0; i < nargs; i++) {
        if (args[i].desconhecida) {
            if (ninc == capinc) {
                capinc = capinc ? capinc * 2 : 4;
                incognitas = v_realloc(incognitas, sizeof(char *) * (size_t)capinc);
            }
            incognitas[ninc++] = def->parametros[i].nome;
        }
    }
    char **livres = NULL;
    int nlivres = 0, caplivres = 0;
    coletar_variaveis(esq, &livres, &nlivres, &caplivres);
    coletar_variaveis(dir, &livres, &nlivres, &caplivres);
    for (int i = 0; i < def->nparametros; i++) {
        for (int k = 0; k < nlivres; k++) {
            if (strcmp(livres[k], def->parametros[i].nome) == 0) livres[k] = "";
        }
    }
    for (int i = 0; i < nlivres; i++) {
        if (!livres[i][0]) continue;
        int repetido = 0;
        for (int k = 0; k < ninc; k++) {
            if (strcmp(incognitas[k], livres[i]) == 0) {
                repetido = 1;
                break;
            }
        }
        for (int k = 0; k < i; k++) {
            if (livres[k][0] && strcmp(livres[k], livres[i]) == 0) {
                repetido = 1;
                break;
            }
        }
        if (!repetido) {
            if (ninc == capinc) {
                capinc = capinc ? capinc * 2 : 4;
                incognitas = v_realloc(incognitas, sizeof(char *) * (size_t)capinc);
            }
            incognitas[ninc++] = livres[i];
        }
    }
    qsort(incognitas, (size_t)ninc, sizeof(char *), comparar_texto_ptr);

    if (ninc == 0) {
        Valor *ve = avaliar(a, esq);
        if (!ve || a->falhou) {
            ambiente_soltar(&a->ambiente);
            return NULL;
        }
        Valor *vd = avaliar(a, dir);
        if (!vd || a->falhou) {
            ambiente_soltar(&a->ambiente);
            return NULL;
        }
        Valor **itens = v_malloc(sizeof(Valor *));
        int n = 0;
        if (valor_igual(ve, vd)) {
            Valor *reg = valor_novo_registro();
            for (int i = 0; i < nargs; i++) {
                if (!args[i].desconhecida) {
                    valor_mapa_definir(reg, def->parametros[i].nome, args[i].valor);
                }
            }
            itens[0] = reg;
            n = 1;
        }
        ambiente_soltar(&a->ambiente);
        return valor_novo_lista(itens, n, 0);
    }

    Problema *p = problema_novo();
    int *ids = v_malloc(sizeof(int) * (size_t)ninc);
    for (int i = 0; i < ninc; i++) {
        DefIncognita *def_inc = obter_incognita(a, incognitas[i]);
        DominioMotor d = def_inc ? dominio_motor_copiar(&def_inc->dominio)
                                 : dominio_motor_intervalo(-1000000, 1000000);
        ids[i] = problema_incognita(p, incognitas[i], d);
    }
    /* Procura usa ids pelo nome; a linearização usa o índice em p->variaveis. */
    Procura procura_local;
    memset(&procura_local, 0, sizeof(procura_local));
    procura_local.variaveis = incognitas;
    procura_local.nvariaveis = ninc;

    char *motivo = NULL;
    Linear le, ld;
    if (!linearizar(a, esq, &procura_local, &le, &motivo) ||
        !linearizar(a, dir, &procura_local, &ld, &motivo)) {
        char *msg = v_formatar("corpo relacional não linear: %s", motivo ? motivo : "?");
        eval_erro(a, "VIN153", msg, t);
        free(msg);
        free(ids);
        ambiente_soltar(&a->ambiente);
        return NULL;
    }
    Linear diff = le;
    linear_somar(&diff, &ld, -1);
    Termo *termos = diff.termos;
    int ntermos = diff.n;
    /* Mantém apenas coeficientes diferentes de zero. */
    int j = 0;
    for (int i = 0; i < ntermos; i++) {
        if (termos[i].coeficiente != 0) termos[j++] = termos[i];
    }
    int64_t rhs = ld.constante - le.constante;
    problema_restricao_linear(p, termos, j, ROP_IGUAL, rhs, "corpo da relação");
    p->todas_solucoes = 1;
    p->tem_limite = 1;
    p->limite_segundos = 2.0;
    Relatorio *r = problema_resolver(p);
    free(ids);

    Valor **saida = v_malloc(sizeof(Valor *) * (size_t)(r->nsolucoes ? r->nsolucoes : 1));
    int nsaida = 0;
    if (r->estado == RES_OTIMO || r->estado == RES_VIAVEL) {
        for (int s = 0; s < r->nsolucoes; s++) {
            SolucaoMotor *sol = &r->solucoes[s];
            Valor *reg = valor_novo_registro();
            for (int i = 0; i < nargs; i++) {
                if (args[i].desconhecida) {
                    int64_t v = 0;
                    int achou = 0;
                    for (int k = 0; k < sol->n; k++) {
                        if (strcmp(sol->nomes[k], def->parametros[i].nome) == 0) {
                            v = sol->valores[k];
                            achou = 1;
                            break;
                        }
                    }
                    if (achou) {
                        valor_mapa_definir(reg, def->parametros[i].nome, valor_novo_inteiro(v));
                        valor_mapa_definir(reg, args[i].nome, valor_novo_inteiro(v));
                    }
                } else {
                    valor_mapa_definir(reg, def->parametros[i].nome, args[i].valor);
                }
            }
            for (int k = 0; k < sol->n; k++) {
                if (!valor_mapa_obter(reg, sol->nomes[k])) {
                    valor_mapa_definir(reg, sol->nomes[k], valor_novo_inteiro(sol->valores[k]));
                }
            }
            saida[nsaida++] = reg;
        }
    }
    ambiente_soltar(&a->ambiente);
    return valor_novo_lista(saida, nsaida, 0);
}

static void consultar_item(Avaliador *a, const char *nome, Expr **argumentos, int nargumentos,
                           Trecho t) {
    ArgConsulta *args = v_malloc(sizeof(ArgConsulta) * (size_t)(nargumentos ? nargumentos : 1));
    for (int i = 0; i < nargumentos; i++) {
        args[i].desconhecida = 0;
        args[i].nome = NULL;
        args[i].valor = NULL;
        if (argumentos[i]->tipo == E_DESCONHECIDA) {
            args[i].desconhecida = 1;
            args[i].nome = argumentos[i]->u.nome;
        } else {
            args[i].valor = avaliar(a, argumentos[i]);
            if (!args[i].valor) return;
        }
    }
    Valor *v = executar_consulta(a, nome, args, nargumentos, t);
    if (!v || a->falhou) return;
    if (v->tipo == V_LISTA) {
        if (v->u.lista.n == 1 && v->u.lista.itens[0]->tipo == V_REGISTRO) {
            Valor *reg = v->u.lista.itens[0];
            for (int i = 0; i < reg->u.mapa.n; i++) {
                ambiente_definir_global(&a->ambiente, reg->u.mapa.itens[i].chave,
                                        reg->u.mapa.itens[i].valor);
            }
        } else if (v->u.lista.n == 0) {
            char *msg = v_formatar("consulta %s: nenhum resultado", nome);
            emitir_linha(a, msg);
            free(msg);
        } else {
            char *msg = v_formatar("consulta %s: %d resultados", nome, v->u.lista.n);
            emitir_linha(a, msg);
            free(msg);
        }
    }
}

/* ------------------------------------------------------------------ */
/* Procura                                                             */
/* ------------------------------------------------------------------ */

static int converter_restricao(Avaliador *a, Expr *expr, Procura *p, Problema *problema,
                               Trecho t) {
    char *motivo = NULL;
    if (expr->tipo == E_CHAMADA && expr->u.chamada.funcao->tipo == E_VARIAVEL &&
        strcmp(expr->u.chamada.funcao->u.nome, "todos_diferentes") == 0) {
        int n = expr->u.chamada.n;
        int64_t *vars = v_malloc(sizeof(int64_t) * (size_t)(n ? n : 1));
        for (int i = 0; i < n; i++) {
            Expr *arg = expr->u.chamada.argumentos[i];
            if (arg->tipo != E_VARIAVEL) {
                eval_erro(a, "VIN148", "todos_diferentes exige variáveis", t);
                free(vars);
                return 0;
            }
            int id = achar_id(p, arg->u.nome);
            if (id < 0) {
                char *msg = v_formatar("incógnita «%s» não declarada na procura", arg->u.nome);
                eval_erro(a, "VIN147", msg, t);
                free(msg);
                free(vars);
                return 0;
            }
            vars[i] = id;
        }
        problema_todos_diferentes(problema, vars, n, "todos_diferentes");
        return 1;
    }
    if (expr->tipo != E_BINARIO) {
        eval_erro(a, "VIN149", "restrição deve ser uma comparação entre expressões lineares", t);
        return 0;
    }
    OperadorBinario op = expr->u.binario.operador;
    OperadorRestricao rop;
    switch (op) {
        case OP_IGUAL: rop = ROP_IGUAL; break;
        case OP_DIFERENTE: rop = ROP_DIFERENTE; break;
        case OP_MENOR: rop = ROP_MENOR; break;
        case OP_MENOR_IGUAL: rop = ROP_MENOR_OU_IGUAL; break;
        case OP_MAIOR: rop = ROP_MAIOR; break;
        case OP_MAIOR_IGUAL: rop = ROP_MAIOR_OU_IGUAL; break;
        default:
            eval_erro(a, "VIN149", "restrição deve ser uma comparação", t);
            return 0;
    }
    Linear esq, dir;
    if (!linearizar(a, expr->u.binario.esquerda, p, &esq, &motivo) ||
        !linearizar(a, expr->u.binario.direita, p, &dir, &motivo)) {
        char *msg = v_formatar("restrição não linear: %s", motivo ? motivo : "?");
        eval_erro(a, "VIN146", msg, t);
        free(msg);
        return 0;
    }
    Linear diff = esq;
    linear_somar(&diff, &dir, -1);
    int j = 0;
    for (int i = 0; i < diff.n; i++) {
        if (diff.termos[i].coeficiente != 0) diff.termos[j++] = diff.termos[i];
    }
    problema_restricao_linear(problema, diff.termos, j, rop,
                              dir.constante - esq.constante, "restrição declarada");
    return 1;
}

static Valor *resolver_procura(Avaliador *a, Procura *p, Trecho t) {
    DominioMotor d = avaliar_dominio(a, &p->dominio, t);
    if (a->falhou) return NULL;
    Problema *problema = problema_novo();
    for (int i = 0; i < p->nvariaveis; i++) {
        DefIncognita *def = obter_incognita(a, p->variaveis[i]);
        DominioMotor dom = def ? dominio_motor_copiar(&def->dominio) : dominio_motor_copiar(&d);
        problema_incognita(problema, p->variaveis[i], dom);
    }
    for (int i = 0; i < p->nrestricoes; i++) {
        if (!converter_restricao(a, p->restricoes[i], p, problema, t)) return NULL;
    }
    for (int i = 0; i < p->nobjetivos; i++) {
        char *motivo = NULL;
        Linear lin;
        if (!linearizar(a, p->objetivos[i].expressao, p, &lin, &motivo)) {
            char *msg = v_formatar("objetivo não linear: %s", motivo ? motivo : "?");
            eval_erro(a, "VIN146", msg, t);
            free(msg);
            return NULL;
        }
        problema_objetivo(problema, lin.termos, lin.n, p->objetivos[i].sentido, "objetivo");
    }
    problema->todas_solucoes = p->entrega == 0;
    problema->tem_limite = p->tem_limite;
    problema->limite_segundos = p->limite_segundos;
    Relatorio *r = problema_resolver(problema);
    return valor_novo_resolucao(r);
}

/* ------------------------------------------------------------------ */
/* Impressão de relatório                                              */
/* ------------------------------------------------------------------ */

static void imprimir_relatorio(Avaliador *a, Relatorio *r) {
    char *linha = v_formatar("estado: %s", estado_rotulo(r->estado));
    emitir_linha(a, linha);
    free(linha);
    if (r->solucao) {
        int n = r->solucao->n;
        int *ordem = v_malloc(sizeof(int) * (size_t)(n ? n : 1));
        for (int i = 0; i < n; i++) ordem[i] = i;
        /* Ordenação simples por nome. */
        for (int i = 0; i < n; i++) {
            for (int k = i + 1; k < n; k++) {
                if (strcmp(r->solucao->nomes[ordem[k]], r->solucao->nomes[ordem[i]]) < 0) {
                    int tmp = ordem[i];
                    ordem[i] = ordem[k];
                    ordem[k] = tmp;
                }
            }
        }
        for (int i = 0; i < n; i++) {
            int idx = ordem[i];
            char *l = v_formatar("%s = %lld", r->solucao->nomes[idx],
                                 (long long)r->solucao->valores[idx]);
            emitir_linha(a, l);
            free(l);
        }
        free(ordem);
        if (r->solucao->nobjetivos > 0) {
            Buf b;
            buf_iniciar(&b);
            buf_adicionar(&b, "objetivos: ");
            for (int i = 0; i < r->solucao->nobjetivos; i++) {
                if (i) buf_adicionar(&b, ", ");
                buf_printf(&b, "%lld", (long long)r->solucao->objetivos[i]);
            }
            emitir_linha(a, buf_terminar(&b));
        }
    }
    char *stats = v_formatar("nós: %llu · propagacoes: %llu · retrocessos: %llu · tempo: %d ms",
                             (unsigned long long)r->estatisticas.nos,
                             (unsigned long long)r->estatisticas.propagacoes,
                             (unsigned long long)r->estatisticas.retrocessos,
                             r->estatisticas.tempo_ms);
    emitir_linha(a, stats);
    free(stats);
    char *prova = v_formatar("prova_de_otimalidade: %s", r->prova_otimalidade ? "sim" : "não");
    emitir_linha(a, prova);
    free(prova);
    if (r->tem_conflito) {
        for (int i = 0; i < r->conflito.n; i++) {
            char *l = v_formatar("conflito: %s", r->conflito.motivos[i]);
            emitir_linha(a, l);
            free(l);
        }
    }
}

/* ------------------------------------------------------------------ */
/* Comandos                                                            */
/* ------------------------------------------------------------------ */

static void executar_examinar(Avaliador *a, Valor *valor, CasoResultado *casos, int ncasos) {
    if (valor->tipo != V_RESOLUCAO) {
        char *msg = v_formatar("examinar exige Resultado, recebeu %s", valor_tipo_nome(valor));
        eval_erro(a, "VIN142", msg, trecho_vazio());
        free(msg);
        return;
    }
    char *estado = normalizar_estado(estado_rotulo(valor->u.resolucao->estado));
    for (int i = 0; i < ncasos; i++) {
        char *nome = normalizar_estado(casos[i].estado);
        int combina = strcmp(nome, estado) == 0 || strcmp(nome, "todos") == 0 ||
                      strcmp(nome, "qualquer") == 0;
        if (combina) {
            Fluxo f = executar_bloco(a, casos[i].corpo, casos[i].ncorpo);
            (void)f;
            return;
        }
    }
}

static Fluxo executar_comando(Avaliador *a, Stmt *s) {
    Fluxo normal = {0, NULL};
    if (a->falhou) return normal;
    switch (s->tipo) {
        case S_VALOR: {
            Valor *v = avaliar(a, s->u.valor.valor);
            if (!v || a->falhou) return normal;
            ambiente_definir(&a->ambiente, s->u.valor.nome, v);
            return normal;
        }
        case S_ATRIBUIR: {
            Valor *v = avaliar(a, s->u.atribuir.valor);
            if (!v || a->falhou) return normal;
            if (s->u.atribuir.alvo->tipo != E_VARIAVEL) {
                eval_erro(a, "VIN135", "atribuição só é suportada em variável simples", s->trecho);
                return normal;
            }
            if (!ambiente_atribuir(&a->ambiente, s->u.atribuir.alvo->u.nome, v)) {
                char *msg = v_formatar("não é possível atribuir a «%s» não declarado",
                                       s->u.atribuir.alvo->u.nome);
                eval_erro(a, "VIN134", msg, s->trecho);
                free(msg);
            }
            return normal;
        }
        case S_REVELAR: {
            Valor *v = avaliar(a, s->u.revelar);
            if (!v || a->falhou) return normal;
            char *texto = valor_exibir(v);
            emitir_linha(a, texto);
            free(texto);
            return normal;
        }
        case S_DEVOLVER: {
            Valor *v = avaliar(a, s->u.devolver);
            if (!v || a->falhou) return normal;
            Fluxo f;
            f.devolver = 1;
            f.valor = v;
            return f;
        }
        case S_SE: {
            Valor *c = avaliar(a, s->u.se.condicao);
            if (!c || a->falhou) return normal;
            int logico;
            if (!valor_para_logico(c, &logico)) {
                eval_erro(a, "VIN136", "condição de «se» deve ser Lógica", s->trecho);
                return normal;
            }
            if (logico) return executar_bloco(a, s->u.se.entao, s->u.se.nentao);
            return executar_bloco(a, s->u.se.senao, s->u.se.nsenao);
        }
        case S_ENQUANTO: {
            uint64_t iteracoes = 0;
            for (;;) {
                Valor *c = avaliar(a, s->u.enquanto.condicao);
                if (!c || a->falhou) return normal;
                int logico;
                if (!valor_para_logico(c, &logico)) {
                    eval_erro(a, "VIN136", "condição de «enquanto» deve ser Lógica", s->trecho);
                    return normal;
                }
                if (!logico) break;
                if (iteracoes >= a->max_iteracoes) {
                    eval_erro(a, "VIN137", "limite de iterações excedido", s->trecho);
                    return normal;
                }
                iteracoes++;
                Fluxo f = executar_bloco(a, s->u.enquanto.corpo, s->u.enquanto.ncorpo);
                if (a->falhou) return normal;
                if (f.devolver) return f;
            }
            return normal;
        }
        case S_PARA: {
            Valor *colecao = avaliar(a, s->u.para.colecao);
            if (!colecao || a->falhou) return normal;
            Valor **itens = NULL;
            int n = 0;
            if (colecao->tipo == V_LISTA || colecao->tipo == V_TUPLA) {
                itens = colecao->u.lista.itens;
                n = colecao->u.lista.n;
            } else if (colecao->tipo == V_MAPA) {
                n = colecao->u.mapa.n;
                itens = v_malloc(sizeof(Valor *) * (size_t)(n ? n : 1));
                for (int i = 0; i < n; i++) itens[i] = valor_novo_texto(colecao->u.mapa.itens[i].chave);
            } else if (colecao->tipo == V_TEXTO) {
                n = utf8_contar(colecao->u.texto);
                itens = v_malloc(sizeof(Valor *) * (size_t)(n ? n : 1));
                size_t pos = 0;
                char tmp[8];
                for (int i = 0; i < n; i++) {
                    utf8_proximo(colecao->u.texto, &pos, tmp, sizeof(tmp));
                    itens[i] = valor_novo_caractere(tmp);
                }
            } else {
                char *msg = v_formatar("não é possível percorrer %s", valor_tipo_nome(colecao));
                eval_erro(a, "VIN138", msg, s->trecho);
                free(msg);
                return normal;
            }
            ambiente_empurrar(&a->ambiente);
            ambiente_definir(&a->ambiente, s->u.para.variavel, valor_novo_nulo());
            Fluxo resultado = normal;
            for (int i = 0; i < n; i++) {
                ambiente_atribuir(&a->ambiente, s->u.para.variavel, itens[i]);
                Fluxo f = executar_bloco(a, s->u.para.corpo, s->u.para.ncorpo);
                if (a->falhou) {
                    ambiente_soltar(&a->ambiente);
                    return normal;
                }
                if (f.devolver) {
                    resultado = f;
                    break;
                }
            }
            ambiente_soltar(&a->ambiente);
            return resultado;
        }
        case S_PROCURAR: {
            Valor *v = resolver_procura(a, s->u.procura, s->trecho);
            if (!v || a->falhou) return normal;
            if (v->tipo == V_RESOLUCAO) imprimir_relatorio(a, v->u.resolucao);
            return normal;
        }
        case S_EXAMINAR: {
            Valor *v = avaliar(a, s->u.examinar.resultado);
            if (!v || a->falhou) return normal;
            executar_examinar(a, v, s->u.examinar.casos, s->u.examinar.ncasos);
            return normal;
        }
        case S_EXPRESSAO: {
            Valor *v = avaliar(a, s->u.expressao);
            if (!v || a->falhou) return normal;
            return normal;
        }
        case S_INICIAR_TRANSACAO:
            if (a->em_transacao) {
                eval_erro(a, "VIN139", "transação já iniciada", s->trecho);
                return normal;
            }
            a->em_transacao = 1;
            a->operacoes_externas++;
            return normal;
        case S_CONFIRMAR_TRANSACAO:
            if (!a->em_transacao) {
                eval_erro(a, "VIN140", "nenhuma transação ativa para confirmar", s->trecho);
                return normal;
            }
            a->em_transacao = 0;
            a->transacoes_confirmadas++;
            return normal;
        case S_REVERTER_TRANSACAO:
            if (!a->em_transacao) {
                eval_erro(a, "VIN141", "nenhuma transação ativa para reverter", s->trecho);
                return normal;
            }
            a->em_transacao = 0;
            a->transacoes_revertidas++;
            return normal;
    }
    return normal;
}

static Fluxo executar_bloco(Avaliador *a, Stmt **corpo, int n) {
    Fluxo normal = {0, NULL};
    ambiente_empurrar(&a->ambiente);
    for (int i = 0; i < n; i++) {
        Fluxo f = executar_comando(a, corpo[i]);
        if (a->falhou) {
            ambiente_soltar(&a->ambiente);
            return normal;
        }
        if (f.devolver) {
            ambiente_soltar(&a->ambiente);
            return f;
        }
    }
    ambiente_soltar(&a->ambiente);
    return normal;
}

/* ------------------------------------------------------------------ */
/* Chamadas                                                            */
/* ------------------------------------------------------------------ */

static Valor *chamar_procedimento(Avaliador *a, DefProcedimento *def, Valor **args, int nargs,
                                  Trecho t) {
    if (a->profundidade > 512) {
        eval_erro(a, "VIN132", "limite de recursão excedido", t);
        return NULL;
    }
    if (def->nparametros != nargs) {
        char *msg = v_formatar("«%s» espera %d argumentos, recebeu %d",
                               def->nome, def->nparametros, nargs);
        eval_erro(a, "VIN133", msg, t);
        free(msg);
        return NULL;
    }
    a->profundidade++;
    ambiente_empurrar(&a->ambiente);
    for (int i = 0; i < nargs; i++) {
        ambiente_definir(&a->ambiente, def->parametros[i].nome, args[i]);
    }
    Valor *retorno = valor_novo_nulo();
    Fluxo f = executar_bloco(a, def->corpo, def->ncorpo);
    if (a->falhou) {
        ambiente_soltar(&a->ambiente);
        a->profundidade--;
        return NULL;
    }
    if (f.devolver) retorno = f.valor;
    ambiente_soltar(&a->ambiente);
    a->profundidade--;
    if (strcmp(def->nome, "principal") == 0) a->principal_chamado = 1;
    return retorno;
}

static Valor *chamar(Avaliador *a, const char *nome, Valor **args, int nargs, Trecho t) {
    int encontrado = 0;
    Valor *r = chamar_builtin(a, nome, args, nargs, t, &encontrado);
    if (encontrado) return r;
    DefProcedimento *def = obter_procedimento(a, nome);
    if (def) return chamar_procedimento(a, def, args, nargs, t);
    char *msg = v_formatar("função ou procedimento «%s» não definido", nome);
    eval_erro(a, "VIN118", msg, t);
    free(msg);
    return NULL;
}

/* ------------------------------------------------------------------ */
/* Avaliação principal                                                 */
/* ------------------------------------------------------------------ */

static Valor *avaliar(Avaliador *a, Expr *e) {
    if (!e || a->falhou) return NULL;
    switch (e->tipo) {
        case E_INTEIRO: return valor_novo_inteiro(e->u.inteiro);
        case E_DECIMAL: return valor_novo_decimal(e->u.decimal);
        case E_TEXTO: return valor_novo_texto(e->u.texto);
        case E_LOGICO: return valor_novo_logico(e->u.logico);
        case E_NULO: return valor_novo_nulo();
        case E_VARIAVEL: {
            Valor *v = ambiente_obter(&a->ambiente, e->u.nome);
            if (!v) {
                char *msg = v_formatar("nome «%s» não definido", e->u.nome);
                eval_erro(a, "VIN101", msg, e->trecho);
                free(msg);
                return NULL;
            }
            return v;
        }
        case E_DESCONHECIDA: {
            char *msg = v_formatar("a incógnita «?%s» só pode ser usada em consulta relacional",
                                   e->u.nome);
            eval_erro(a, "VIN102", msg, e->trecho);
            free(msg);
            return NULL;
        }
        case E_LISTA:
        case E_TUPLA: {
            int n = e->u.lista.n;
            Valor **itens = v_malloc(sizeof(Valor *) * (size_t)(n ? n : 1));
            for (int i = 0; i < n; i++) {
                itens[i] = avaliar(a, e->u.lista.itens[i]);
                if (!itens[i] || a->falhou) return NULL;
            }
            return valor_novo_lista(itens, n, e->tipo == E_TUPLA);
        }
        case E_BLOCO:
            return avaliar(a, e->u.bloco);
        case E_MEMBRO:
            return avaliar_membro(a, e);
        case E_BINARIO:
            return avaliar_binario(a, e);
        case E_UNARIO: {
            Valor *v = avaliar(a, e->u.unario.operando);
            if (!v || a->falhou) return NULL;
            if (e->u.unario.operador == OPU_NAO) {
                int b;
                if (!valor_para_logico(v, &b)) {
                    eval_erro(a, "VIN104", "«não» exige Lógico", e->trecho);
                    return NULL;
                }
                return valor_novo_logico(!b);
            }
            switch (v->tipo) {
                case V_INTEIRO:
                    if (v->u.inteiro == INT64_MIN) {
                        eval_erro(a, "VIN105", "transbordamento na negação", e->trecho);
                        return NULL;
                    }
                    return valor_novo_inteiro(-v->u.inteiro);
                case V_DECIMAL: return valor_novo_decimal(-v->u.decimal);
                case V_REAL: return valor_novo_real(-v->u.real);
                default: {
                    char *msg = v_formatar("negação inválida para %s", valor_tipo_nome(v));
                    eval_erro(a, "VIN105", msg, e->trecho);
                    free(msg);
                    return NULL;
                }
            }
        }
        case E_CHAMADA: {
            if (e->u.chamada.funcao->tipo != E_VARIAVEL) {
                eval_erro(a, "VIN106", "chamada exige nome de função", e->trecho);
                return NULL;
            }
            int n = e->u.chamada.n;
            Valor **args = v_malloc(sizeof(Valor *) * (size_t)(n ? n : 1));
            for (int i = 0; i < n; i++) {
                args[i] = avaliar(a, e->u.chamada.argumentos[i]);
                if (!args[i] || a->falhou) return NULL;
            }
            return chamar(a, e->u.chamada.funcao->u.nome, args, n, e->trecho);
        }
        case E_CHAMADA_RELACAO: {
            int n = e->u.chamada_relacao.n;
            ArgConsulta *args = v_malloc(sizeof(ArgConsulta) * (size_t)(n ? n : 1));
            for (int i = 0; i < n; i++) {
                Expr *arg = e->u.chamada_relacao.argumentos[i];
                if (arg->tipo == E_DESCONHECIDA) {
                    args[i].desconhecida = 1;
                    args[i].nome = arg->u.nome;
                    args[i].valor = NULL;
                } else {
                    args[i].desconhecida = 0;
                    args[i].nome = NULL;
                    args[i].valor = avaliar(a, arg);
                    if (!args[i].valor || a->falhou) return NULL;
                }
            }
            return executar_consulta(a, e->u.chamada_relacao.nome, args, n, e->trecho);
        }
        case E_PROCURA:
            return resolver_procura(a, e->u.procura, e->trecho);
        case E_SE: {
            Valor *c = avaliar(a, e->u.se.condicao);
            if (!c || a->falhou) return NULL;
            int logico;
            if (!valor_para_logico(c, &logico)) {
                eval_erro(a, "VIN136", "condição de «se» deve ser Lógica", e->trecho);
                return NULL;
            }
            return avaliar(a, logico ? e->u.se.entao : e->u.se.senao);
        }
    }
    return NULL;
}

/* ------------------------------------------------------------------ */
/* Itens                                                               */
/* ------------------------------------------------------------------ */

static void executar_item(Avaliador *a, Item *item) {
    switch (item->tipo) {
        case I_FATO:
        case I_VALOR: {
            Valor *v = avaliar(a, item->valor);
            if (!v || a->falhou) return;
            ambiente_definir_global(&a->ambiente, item->nome, v);
            return;
        }
        case I_REVELAR: {
            a->tem_execucao_topo = 1;
            Valor *v = avaliar(a, item->valor);
            if (!v || a->falhou) return;
            char *texto = valor_exibir(v);
            emitir_linha(a, texto);
            free(texto);
            return;
        }
        case I_ENTIDADE: {
            a->entidades = v_realloc(a->entidades,
                                     sizeof(DefEntidade) * (size_t)(a->nentidades + 1));
            DefEntidade *d = &a->entidades[a->nentidades++];
            d->nome = v_strdup(item->nome);
            d->campos = item->campos;
            d->ncampos = item->ncampos;
            return;
        }
        case I_RELACAO:
            registrar_relacao(a, item);
            return;
        case I_CONSULTAR:
            a->tem_execucao_topo = 1;
            consultar_item(a, item->nome, item->argumentos, item->nargumentos, item->trecho);
            return;
        case I_INCOGNITA: {
            DominioMotor d = avaliar_dominio(a, &item->dominio, item->trecho);
            if (a->falhou) return;
            registrar_incognita(a, item->nome, d);
            return;
        }
        case I_CONTRATO:
            a->contratos = v_realloc(a->contratos,
                                     sizeof(DefContrato) * (size_t)(a->ncontratos + 1));
            a->contratos[a->ncontratos].nome = v_strdup(item->nome);
            a->contratos[a->ncontratos].exigencias = item->exigencias;
            a->contratos[a->ncontratos].nexigencias = item->nexigencias;
            a->contratos[a->ncontratos].garantias = item->garantias;
            a->contratos[a->ncontratos].ngarantias = item->ngarantias;
            a->ncontratos++;
            return;
        case I_PROCEDIMENTO:
        case I_OPERACAO:
            registrar_procedimento(a, item);
            return;
        case I_PROCURAR: {
            a->tem_execucao_topo = 1;
            Valor *v = resolver_procura(a, item->procura, item->trecho);
            if (!v || a->falhou) return;
            if (v->tipo == V_RESOLUCAO) imprimir_relatorio(a, v->u.resolucao);
            return;
        }
        case I_EXAMINAR: {
            a->tem_execucao_topo = 1;
            Valor *v = avaliar(a, item->valor);
            if (!v || a->falhou) return;
            executar_examinar(a, v, item->casos, item->ncasos);
            return;
        }
        case I_TABELA:
        case I_SERVICO:
        case I_INTERFACE:
            return;
    }
}

/* ------------------------------------------------------------------ */
/* API                                                                 */
/* ------------------------------------------------------------------ */

Avaliador *avaliador_novo(void) {
    Avaliador *a = v_calloc(1, sizeof(Avaliador));
    a->max_iteracoes = 1000000;
    return a;
}

void avaliador_reiniciar(Avaliador *a) {
    if (!a) return;
    ambiente_limpar(&a->ambiente);
    a->nrelacoes = 0;
    a->nprocedimentos = 0;
    a->nincognitas = 0;
    a->nentidades = 0;
    a->ncontratos = 0;
    a->falhou = 0;
    a->em_transacao = 0;
    a->profundidade = 0;
    a->tem_execucao_topo = 0;
    a->principal_chamado = 0;
    a->transacoes_confirmadas = 0;
    a->transacoes_revertidas = 0;
    a->operacoes_externas = 0;
}

int avaliador_executar(Avaliador *a, const Programa *programa, Buf *saida, Erro *erro) {
    a->saida = saida;
    a->erro = erro;
    a->falhou = 0;
    a->tem_execucao_topo = 0;
    a->principal_chamado = 0;
    for (int i = 0; i < programa->nitens; i++) {
        executar_item(a, programa->itens[i]);
        if (a->falhou) break;
    }
    if (!a->falhou && !a->tem_execucao_topo) {
        DefProcedimento *principal = obter_procedimento(a, "principal");
        if (principal) {
            chamar_procedimento(a, principal, NULL, 0, trecho_vazio());
        }
    }
    return !a->falhou;
}
