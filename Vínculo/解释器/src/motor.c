/* Motor finito de restrições: domínios, propagação, busca e otimização. */
#include "vinculo.h"

#include <limits.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

/* ------------------------------------------------------------------ */
/* Domínios                                                            */
/* ------------------------------------------------------------------ */

static int comparar_i64(const void *a, const void *b) {
    int64_t x = *(const int64_t *)a;
    int64_t y = *(const int64_t *)b;
    return x < y ? -1 : x > y ? 1 : 0;
}

static DominioMotor dominio_vazio(void) {
    DominioMotor d;
    memset(&d, 0, sizeof(d));
    d.tipo = DOM_MOTOR_CONJUNTO;
    return d;
}

DominioMotor dominio_motor_intervalo(int64_t minimo, int64_t maximo) {
    DominioMotor d;
    memset(&d, 0, sizeof(d));
    if (minimo > maximo) return dominio_vazio();
    d.tipo = DOM_MOTOR_INTERVALO;
    d.minimo = minimo;
    d.maximo = maximo;
    return d;
}

DominioMotor dominio_motor_conjunto(const int64_t *valores, int n) {
    DominioMotor d;
    memset(&d, 0, sizeof(d));
    d.tipo = DOM_MOTOR_CONJUNTO;
    if (n <= 0) return d;
    int64_t *copia = v_malloc(sizeof(int64_t) * (size_t)n);
    memcpy(copia, valores, sizeof(int64_t) * (size_t)n);
    qsort(copia, (size_t)n, sizeof(int64_t), comparar_i64);
    int unicos = 0;
    for (int i = 0; i < n; i++) {
        if (unicos == 0 || copia[i] != copia[unicos - 1]) copia[unicos++] = copia[i];
    }
    d.valores = copia;
    d.n = unicos;
    d.capacidade = n;
    return d;
}

DominioMotor dominio_motor_copiar(const DominioMotor *d) {
    DominioMotor r = *d;
    if (d->tipo == DOM_MOTOR_CONJUNTO && d->n > 0) {
        r.valores = v_malloc(sizeof(int64_t) * (size_t)d->n);
        memcpy(r.valores, d->valores, sizeof(int64_t) * (size_t)d->n);
        r.capacidade = d->n;
    } else {
        r.valores = NULL;
        r.n = 0;
        r.capacidade = 0;
    }
    return r;
}

void dominio_motor_liberar(DominioMotor *d) {
    if (!d) return;
    free(d->valores);
    d->valores = NULL;
    d->n = 0;
    d->capacidade = 0;
}

static int dominio_minimo(const DominioMotor *d, int64_t *saida) {
    if (d->tipo == DOM_MOTOR_INTERVALO) {
        if (d->minimo > d->maximo) return 0;
        *saida = d->minimo;
        return 1;
    }
    if (d->n <= 0) return 0;
    *saida = d->valores[0];
    return 1;
}

static int dominio_maximo(const DominioMotor *d, int64_t *saida) {
    if (d->tipo == DOM_MOTOR_INTERVALO) {
        if (d->minimo > d->maximo) return 0;
        *saida = d->maximo;
        return 1;
    }
    if (d->n <= 0) return 0;
    *saida = d->valores[d->n - 1];
    return 1;
}

int dominio_motor_tamanho(const DominioMotor *d) {
    if (d->tipo == DOM_MOTOR_INTERVALO) {
        if (d->minimo > d->maximo) return 0;
        __int128 n = (__int128)d->maximo - (__int128)d->minimo + 1;
        if (n > (__int128)INT_MAX) return INT_MAX;
        return (int)n;
    }
    return d->n;
}

int dominio_motor_fixo(const DominioMotor *d, int64_t *saida) {
    if (d->tipo == DOM_MOTOR_INTERVALO) {
        if (d->minimo == d->maximo && d->minimo <= d->maximo) {
            *saida = d->minimo;
            return 1;
        }
        return 0;
    }
    if (d->n == 1) {
        *saida = d->valores[0];
        return 1;
    }
    return 0;
}

static int dominio_contem(const DominioMotor *d, int64_t v) {
    if (d->tipo == DOM_MOTOR_INTERVALO) return v >= d->minimo && v <= d->maximo;
    int lo = 0, hi = d->n - 1;
    while (lo <= hi) {
        int meio = (lo + hi) / 2;
        if (d->valores[meio] == v) return 1;
        if (d->valores[meio] < v) lo = meio + 1;
        else hi = meio - 1;
    }
    return 0;
}

int dominio_motor_valores(const DominioMotor *d, int64_t **saida, int *n) {
    *saida = NULL;
    *n = 0;
    if (d->tipo == DOM_MOTOR_INTERVALO) {
        if (d->minimo > d->maximo) return 0;
        __int128 total = (__int128)d->maximo - (__int128)d->minimo + 1;
        if (total > 10000000) total = 10000000;
        *n = (int)total;
        *saida = v_malloc(sizeof(int64_t) * (size_t)*n);
        for (int i = 0; i < *n; i++) (*saida)[i] = d->minimo + i;
        return 1;
    }
    if (d->n <= 0) return 0;
    *saida = v_malloc(sizeof(int64_t) * (size_t)d->n);
    memcpy(*saida, d->valores, sizeof(int64_t) * (size_t)d->n);
    *n = d->n;
    return 1;
}

static int dominio_restringir_intervalo(DominioMotor *d, int64_t minimo, int64_t maximo) {
    if (minimo > maximo) {
        static const int64_t vazio[1] = {0};
        DominioMotor v = dominio_motor_conjunto(vazio, 0);
        dominio_motor_liberar(d);
        *d = v;
        return 1;
    }
    if (d->tipo == DOM_MOTOR_INTERVALO) {
        int64_t novo_lo = d->minimo > minimo ? d->minimo : minimo;
        int64_t novo_hi = d->maximo < maximo ? d->maximo : maximo;
        if (novo_lo == d->minimo && novo_hi == d->maximo) return 0;
        d->minimo = novo_lo;
        d->maximo = novo_hi;
        return 1;
    }
    int antes = d->n;
    int j = 0;
    for (int i = 0; i < d->n; i++) {
        if (d->valores[i] >= minimo && d->valores[i] <= maximo) d->valores[j++] = d->valores[i];
    }
    d->n = j;
    return j != antes;
}

static int dominio_remover(DominioMotor *d, int64_t valor) {
    if (d->tipo == DOM_MOTOR_INTERVALO) {
        if (valor < d->minimo || valor > d->maximo) return 0;
        if (d->minimo == d->maximo) {
            d->minimo = 1;
            d->maximo = 0;
            return 1;
        }
        if (valor == d->minimo) {
            d->minimo++;
            return 1;
        }
        if (valor == d->maximo) {
            d->maximo--;
            return 1;
        }
        __int128 total = (__int128)d->maximo - (__int128)d->minimo + 1;
        if (total > 10000000) return 0;
        int n = (int)total;
        int64_t *vals = v_malloc(sizeof(int64_t) * (size_t)n);
        int j = 0;
        for (int64_t v = d->minimo; v <= d->maximo; v++) {
            if (v != valor) vals[j++] = v;
        }
        d->tipo = DOM_MOTOR_CONJUNTO;
        free(d->valores);
        d->valores = vals;
        d->n = j;
        d->capacidade = n;
        return 1;
    }
    int lo = 0, hi = d->n - 1, pos = -1;
    while (lo <= hi) {
        int meio = (lo + hi) / 2;
        if (d->valores[meio] == valor) {
            pos = meio;
            break;
        }
        if (d->valores[meio] < valor) lo = meio + 1;
        else hi = meio - 1;
    }
    if (pos < 0) return 0;
    memmove(&d->valores[pos], &d->valores[pos + 1],
            sizeof(int64_t) * (size_t)(d->n - pos - 1));
    d->n--;
    return 1;
}


static int dominio_esta_vazio(const DominioMotor *d) {
    if (d->tipo == DOM_MOTOR_INTERVALO) return d->minimo > d->maximo;
    return d->n == 0;
}

/* Conjunto hash auxiliar para todos_diferentes. */
typedef struct {
    int64_t *chaves;
    unsigned char *usado;
    size_t capacidade;
    size_t n;
} ConjuntoHash;

static uint64_t hash_i64(int64_t v) {
    uint64_t x = (uint64_t)v;
    x ^= x >> 33;
    x *= 0xff51afd7ed558ccdULL;
    x ^= x >> 33;
    x *= 0xc4ceb9fe1a85ec53ULL;
    x ^= x >> 33;
    return x;
}

static void conjunto_hash_iniciar(ConjuntoHash *c, size_t capacidade) {
    c->capacidade = 16;
    while (c->capacidade < capacidade * 2) c->capacidade *= 2;
    c->chaves = v_malloc(sizeof(int64_t) * c->capacidade);
    c->usado = v_calloc(c->capacidade, 1);
    c->n = 0;
}

static void conjunto_hash_liberar(ConjuntoHash *c) {
    free(c->chaves);
    free(c->usado);
    c->chaves = NULL;
    c->usado = NULL;
    c->n = 0;
}

static int conjunto_hash_inserir(ConjuntoHash *c, int64_t v) {
    size_t i = (size_t)hash_i64(v) & (c->capacidade - 1);
    while (c->usado[i]) {
        if (c->chaves[i] == v) return 0;
        i = (i + 1) & (c->capacidade - 1);
    }
    c->usado[i] = 1;
    c->chaves[i] = v;
    c->n++;
    return 1;
}

/* ------------------------------------------------------------------ */
/* Problema                                                            */
/* ------------------------------------------------------------------ */

Problema *problema_novo(void) {
    return v_calloc(1, sizeof(Problema));
}

int problema_incognita(Problema *p, const char *nome, DominioMotor d) {
    p->incognitas = v_realloc(p->incognitas, sizeof(Incognita) * (size_t)(p->nincognitas + 1));
    int id = p->nincognitas++;
    p->incognitas[id].nome = v_strdup(nome);
    p->incognitas[id].dominio = d;
    return id;
}

void problema_restricao_linear(Problema *p, Termo *termos, int n, OperadorRestricao op,
                               int64_t rhs, const char *rotulo) {
    p->restricoes = v_realloc(p->restricoes, sizeof(Restricao) * (size_t)(p->nrestricoes + 1));
    Restricao *r = &p->restricoes[p->nrestricoes++];
    memset(r, 0, sizeof(*r));
    r->tipo = REST_LINEAR;
    r->termos = termos;
    r->ntermos = n;
    r->operador = op;
    r->lado_direito = rhs;
    r->rotulo = v_strdup(rotulo ? rotulo : "restrição");
}

void problema_todos_diferentes(Problema *p, int64_t *vars, int n, const char *rotulo) {
    p->restricoes = v_realloc(p->restricoes, sizeof(Restricao) * (size_t)(p->nrestricoes + 1));
    Restricao *r = &p->restricoes[p->nrestricoes++];
    memset(r, 0, sizeof(*r));
    r->tipo = REST_TODOS_DIFERENTES;
    r->variaveis = vars;
    r->nvariaveis = n;
    r->rotulo = v_strdup(rotulo ? rotulo : "todos_diferentes");
}

void problema_objetivo(Problema *p, Termo *termos, int n, int sentido, const char *rotulo) {
    p->objetivos = v_realloc(p->objetivos, sizeof(Objetivo) * (size_t)(p->nobjetivos + 1));
    Objetivo *o = &p->objetivos[p->nobjetivos++];
    memset(o, 0, sizeof(*o));
    o->termos = termos;
    o->ntermos = n;
    o->sentido = sentido;
    o->rotulo = v_strdup(rotulo ? rotulo : "objetivo");
}

const char *estado_rotulo(EstadoResolucao e) {
    switch (e) {
        case RES_OTIMO: return "Ótimo";
        case RES_VIAVEL: return "Viável";
        case RES_IMPOSSIVEL: return "Impossível";
        case RES_DESCONHECIDO: return "Desconhecido";
        case RES_TEMPO_ESGOTADO: return "TempoEsgotado";
        case RES_LIMITE_DE_NOS: return "LimiteDeNos";
        case RES_CANCELADO: return "Cancelado";
    }
    return "Desconhecido";
}

/* ------------------------------------------------------------------ */
/* Propagação                                                          */
/* ------------------------------------------------------------------ */

static __int128 piso_div(__int128 a, __int128 b) {
    __int128 q = a / b;
    __int128 r = a % b;
    if (r != 0 && ((r < 0) != (b < 0))) q--;
    return q;
}

static __int128 teto_div(__int128 a, __int128 b) {
    __int128 q = a / b;
    __int128 r = a % b;
    if (r != 0 && ((r < 0) == (b < 0))) q++;
    return q;
}

static int64_t limitar_i64(__int128 v) {
    if (v > (__int128)INT64_MAX) return INT64_MAX;
    if (v < (__int128)INT64_MIN) return INT64_MIN;
    return (int64_t)v;
}

static int propagar_linear(const Restricao *r, DominioMotor *doms,
                           int *mudancas, int *nmudancas, char **motivo) {
    if (r->ntermos == 0) {
        int ok = 0;
        switch (r->operador) {
            case ROP_IGUAL: ok = (0 == r->lado_direito); break;
            case ROP_DIFERENTE: ok = (0 != r->lado_direito); break;
            case ROP_MENOR: ok = (0 < r->lado_direito); break;
            case ROP_MENOR_OU_IGUAL: ok = (0 <= r->lado_direito); break;
            case ROP_MAIOR: ok = (0 > r->lado_direito); break;
            case ROP_MAIOR_OU_IGUAL: ok = (0 >= r->lado_direito); break;
        }
        if (!ok) {
            *motivo = v_formatar("a restrição «%s» é falsa sem incógnitas", r->rotulo);
            return 0;
        }
        return 1;
    }

    __int128 soma_min = 0, soma_max = 0;
    __int128 *t_min = v_malloc(sizeof(__int128) * (size_t)r->ntermos);
    __int128 *t_max = v_malloc(sizeof(__int128) * (size_t)r->ntermos);
    for (int i = 0; i < r->ntermos; i++) {
        int64_t var = r->termos[i].variavel;
        int64_t coef = r->termos[i].coeficiente;
        int64_t lo, hi;
        if (!dominio_minimo(&doms[var], &lo) || !dominio_maximo(&doms[var], &hi)) {
            *motivo = v_formatar("domínio vazio na restrição «%s»", r->rotulo);
            free(t_min);
            free(t_max);
            return 0;
        }
        __int128 a = (__int128)lo * coef;
        __int128 b = (__int128)hi * coef;
        if (a > b) {
            __int128 tmp = a;
            a = b;
            b = tmp;
        }
        t_min[i] = a;
        t_max[i] = b;
        soma_min += a;
        soma_max += b;
    }
    __int128 alvo = (__int128)r->lado_direito;
    int compativel = 0;
    switch (r->operador) {
        case ROP_IGUAL: compativel = soma_min <= alvo && alvo <= soma_max; break;
        case ROP_DIFERENTE: compativel = !(soma_min == alvo && soma_max == alvo); break;
        case ROP_MENOR: compativel = soma_min < alvo; break;
        case ROP_MENOR_OU_IGUAL: compativel = soma_min <= alvo; break;
        case ROP_MAIOR: compativel = soma_max > alvo; break;
        case ROP_MAIOR_OU_IGUAL: compativel = soma_max >= alvo; break;
    }
    if (!compativel) {
        *motivo = v_formatar("«%s» é incompatível com os domínios atuais "
                             "(soma entre %.0f e %.0f, esperado %lld)",
                             r->rotulo, (double)soma_min, (double)soma_max,
                             (long long)r->lado_direito);
        free(t_min);
        free(t_max);
        return 0;
    }

    if (r->operador == ROP_DIFERENTE) {
        if (soma_min == soma_max) {
            if (soma_min == alvo) {
                *motivo = v_formatar("«%s» exige valores diferentes, mas a soma está fixa",
                                     r->rotulo);
                free(t_min);
                free(t_max);
                return 0;
            }
            /* Soma fixa e diferente do alvo: restrição já satisfeita. */
            free(t_min);
            free(t_max);
            return 1;
        }
        int alvo_idx = -1;
        for (int i = 0; i < r->ntermos; i++) {
            if (t_min[i] != t_max[i]) {
                alvo_idx = i;
                break;
            }
        }
        if (alvo_idx >= 0) {
            int outros_fixos = 1;
            __int128 soma_outros = 0;
            for (int i = 0; i < r->ntermos; i++) {
                if (i == alvo_idx) continue;
                if (t_min[i] != t_max[i]) {
                    outros_fixos = 0;
                    break;
                }
                soma_outros += t_min[i];
            }
            int64_t coef = r->termos[alvo_idx].coeficiente;
            if (outros_fixos && coef != 0) {
                __int128 proibido = alvo - soma_outros;
                if (proibido % (__int128)coef == 0) {
                    int64_t p = (int64_t)(proibido / (__int128)coef);
                    int64_t var = r->termos[alvo_idx].variavel;
                    if (dominio_contem(&doms[var], p)) {
                        dominio_remover(&doms[var], p);
                        if (dominio_esta_vazio(&doms[var])) {
                            *motivo = v_formatar("«%s» removeu o último valor de uma incógnita",
                                                 r->rotulo);
                            free(t_min);
                            free(t_max);
                            return 0;
                        }
                        mudancas[(*nmudancas)++] = (int)var;
                    }
                }
            }
        }
        free(t_min);
        free(t_max);
        return 1;
    }

    for (int i = 0; i < r->ntermos; i++) {
        int64_t coef = r->termos[i].coeficiente;
        if (coef == 0) continue;
        __int128 outros_min = soma_min - t_min[i];
        __int128 outros_max = soma_max - t_max[i];
        int tem_inf = 0, tem_sup = 0;
        __int128 inf = 0, sup = 0;
        switch (r->operador) {
            case ROP_IGUAL:
                inf = alvo - outros_max;
                sup = alvo - outros_min;
                tem_inf = tem_sup = 1;
                break;
            case ROP_MENOR:
                sup = alvo - outros_min - 1;
                tem_sup = 1;
                break;
            case ROP_MENOR_OU_IGUAL:
                sup = alvo - outros_min;
                tem_sup = 1;
                break;
            case ROP_MAIOR:
                inf = alvo - outros_max + 1;
                tem_inf = 1;
                break;
            case ROP_MAIOR_OU_IGUAL:
                inf = alvo - outros_max;
                tem_inf = 1;
                break;
            case ROP_DIFERENTE:
                break;
        }
        __int128 c = (__int128)coef;
        int64_t novo_lo = INT64_MIN;
        int64_t novo_hi = INT64_MAX;
        if (tem_inf) {
            if (c > 0) novo_lo = limitar_i64(teto_div(inf, c));
            else novo_hi = limitar_i64(piso_div(inf, c));
        }
        if (tem_sup) {
            if (c > 0) novo_hi = limitar_i64(piso_div(sup, c));
            else novo_lo = limitar_i64(teto_div(sup, c));
        }
        int64_t var = r->termos[i].variavel;
        if (dominio_restringir_intervalo(&doms[var], novo_lo, novo_hi)) {
            if (dominio_esta_vazio(&doms[var])) {
                *motivo = v_formatar("«%s» esvaziou o domínio de uma incógnita", r->rotulo);
                free(t_min);
                free(t_max);
                return 0;
            }
            mudancas[(*nmudancas)++] = (int)var;
        }
    }
    free(t_min);
    free(t_max);
    return 1;
}

static int propagar_todos_diferentes(const Restricao *r, DominioMotor *doms,
                                     int *mudancas, int *nmudancas, char **motivo) {
    ConjuntoHash fixos;
    conjunto_hash_iniciar(&fixos, (size_t)r->nvariaveis + 1);
    for (int i = 0; i < r->nvariaveis; i++) {
        int64_t x;
        if (dominio_motor_fixo(&doms[r->variaveis[i]], &x)) {
            if (!conjunto_hash_inserir(&fixos, x)) {
                *motivo = v_formatar("«%s»: duas incógnitas receberam o mesmo valor %lld",
                                     r->rotulo, (long long)x);
                conjunto_hash_liberar(&fixos);
                return 0;
            }
        }
    }
    ConjuntoHash uniao;
    conjunto_hash_iniciar(&uniao, (size_t)r->nvariaveis * 2 + 1);
    int suficiente = 0;
    for (int i = 0; i < r->nvariaveis && !suficiente; i++) {
        int64_t *vals = NULL;
        int n = 0;
        dominio_motor_valores(&doms[r->variaveis[i]], &vals, &n);
        for (int k = 0; k < n; k++) {
            conjunto_hash_inserir(&uniao, vals[k]);
            if ((int)uniao.n >= r->nvariaveis) {
                suficiente = 1;
                break;
            }
        }
        free(vals);
    }
    if (!suficiente && (int)uniao.n < r->nvariaveis) {
        *motivo = v_formatar("«%s»: %d incógnitas não podem ser todas diferentes "
                             "com apenas %zu valores disponíveis",
                             r->rotulo, r->nvariaveis, uniao.n);
        conjunto_hash_liberar(&fixos);
        conjunto_hash_liberar(&uniao);
        return 0;
    }
    conjunto_hash_liberar(&uniao);

    for (int i = 0; i < r->nvariaveis; i++) {
        int64_t var = r->variaveis[i];
        int64_t x;
        if (dominio_motor_fixo(&doms[var], &x)) continue;
        int removeu = 0;
        for (size_t k = 0; k < fixos.capacidade; k++) {
            if (fixos.usado[k]) removeu |= dominio_remover(&doms[var], fixos.chaves[k]);
        }
        if (dominio_esta_vazio(&doms[var])) {
            *motivo = v_formatar("«%s» esvaziou um domínio", r->rotulo);
            conjunto_hash_liberar(&fixos);
            return 0;
        }
        if (removeu) mudancas[(*nmudancas)++] = (int)var;
    }
    conjunto_hash_liberar(&fixos);
    return 1;
}

static int propagar_restricao(const Restricao *r, DominioMotor *doms,
                              int *mudancas, int *nmudancas, char **motivo) {
    if (r->tipo == REST_LINEAR) {
        return propagar_linear(r, doms, mudancas, nmudancas, motivo);
    }
    return propagar_todos_diferentes(r, doms, mudancas, nmudancas, motivo);
}

/* ------------------------------------------------------------------ */
/* Solver                                                              */
/* ------------------------------------------------------------------ */

typedef enum {
    INTERRUPCAO_NENHUMA,
    INTERRUPCAO_TEMPO,
    INTERRUPCAO_NOS,
    INTERRUPCAO_SOLUCOES,
    INTERRUPCAO_CANCELADO
} Interrupcao;

typedef struct {
    Problema *problema;
    Interrupcao interrupcao;
    int motivo_interrupcao;
    double inicio_ms;
    double limite_ms;
    uint64_t nos;
    uint64_t retrocessos;
    uint64_t propagacoes;
    uint64_t mudancas;
    uint64_t solucoes_encontradas;
    int profundidade_maxima;
    SolucaoMotor *melhor;
    SolucaoMotor *solucoes;
    int nsolucoes;
    int conf_criado;
    char *conf_motivo;
    char *conf_restricao;
    int **por_variavel;
    int *npor_variavel;
} Solver;

static double agora_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1000.0 + (double)ts.tv_nsec / 1000000.0;
}

static int deve_interromper(Solver *s) {
    if (s->interrupcao != INTERRUPCAO_NENHUMA) return 1;
    if (s->problema->tem_limite && s->limite_ms >= 0) {
        if (agora_ms() - s->inicio_ms >= s->limite_ms) {
            s->interrupcao = INTERRUPCAO_TEMPO;
            return 1;
        }
    }
    return 0;
}

static int propagar_fila(Solver *s, DominioMotor *doms, int *fila, int *nfila,
                         unsigned char *na_fila) {
    int mudancas_cap = s->problema->nincognitas + 16;
    for (int i = 0; i < s->problema->nrestricoes; i++) {
        int extra = s->problema->restricoes[i].tipo == REST_LINEAR
            ? s->problema->restricoes[i].ntermos
            : s->problema->restricoes[i].nvariaveis;
        if (mudancas_cap < extra + 16) mudancas_cap = extra + 16;
    }
    int *mudancas = v_malloc(sizeof(int) * (size_t)mudancas_cap);
    while (*nfila > 0) {
        int id = fila[0];
        memmove(fila, fila + 1, sizeof(int) * (size_t)(*nfila - 1));
        (*nfila)--;
        na_fila[id] = 0;
        if (deve_interromper(s)) {
            free(mudancas);
            return 0;
        }
        s->propagacoes++;
        int nmudancas = 0;
        char *motivo = NULL;
        int ok = propagar_restricao(&s->problema->restricoes[id], doms,
                                    mudancas, &nmudancas, &motivo);
        if (!ok) {
            if (!s->conf_criado) {
                s->conf_criado = 1;
                s->conf_motivo = motivo ? motivo : v_strdup("restrição insatisfazível");
                s->conf_restricao = v_strdup(s->problema->restricoes[id].rotulo);
            } else {
                free(motivo);
            }
            free(mudancas);
            return 0;
        }
        for (int i = 0; i < nmudancas; i++) {
            int var = mudancas[i];
            s->mudancas++;
            for (int k = 0; k < s->npor_variavel[var]; k++) {
                int outro = s->por_variavel[var][k];
                if (!na_fila[outro]) {
                    na_fila[outro] = 1;
                    fila[*nfila] = outro;
                    (*nfila)++;
                }
            }
        }
    }
    free(mudancas);
    return 1;
}

static int propagar(Solver *s, DominioMotor *doms, int var_unica) {
    int nr = s->problema->nrestricoes;
    int *fila = v_malloc(sizeof(int) * (size_t)(nr + 1));
    unsigned char *na_fila = v_calloc((size_t)(nr + 1), 1);
    int nfila = 0;
    if (var_unica >= 0) {
        for (int i = 0; i < s->npor_variavel[var_unica]; i++) {
            int id = s->por_variavel[var_unica][i];
            if (!na_fila[id]) {
                na_fila[id] = 1;
                fila[nfila++] = id;
            }
        }
    } else {
        for (int i = 0; i < nr; i++) {
            na_fila[i] = 1;
            fila[nfila++] = i;
        }
    }
    int ok = propagar_fila(s, doms, fila, &nfila, na_fila);
    free(fila);
    free(na_fila);
    return ok;
}

static DominioMotor *copiar_dominios(Solver *s, DominioMotor *doms) {
    int n = s->problema->nincognitas;
    DominioMotor *copia = v_malloc(sizeof(DominioMotor) * (size_t)(n ? n : 1));
    for (int i = 0; i < n; i++) copia[i] = dominio_motor_copiar(&doms[i]);
    return copia;
}

static void liberar_dominios(Solver *s, DominioMotor *doms) {
    for (int i = 0; i < s->problema->nincognitas; i++) dominio_motor_liberar(&doms[i]);
    free(doms);
}

static int restricao_satisfeita(const Restricao *r, const int64_t *valores) {
    if (r->tipo == REST_LINEAR) {
        __int128 soma = 0;
        for (int i = 0; i < r->ntermos; i++) {
            soma += (__int128)valores[r->termos[i].variavel] * r->termos[i].coeficiente;
        }
        __int128 alvo = (__int128)r->lado_direito;
        switch (r->operador) {
            case ROP_IGUAL: return soma == alvo;
            case ROP_DIFERENTE: return soma != alvo;
            case ROP_MENOR: return soma < alvo;
            case ROP_MENOR_OU_IGUAL: return soma <= alvo;
            case ROP_MAIOR: return soma > alvo;
            case ROP_MAIOR_OU_IGUAL: return soma >= alvo;
        }
        return 0;
    }
    for (int i = 1; i < r->nvariaveis; i++) {
        for (int k = 0; k < i; k++) {
            if (valores[r->variaveis[i]] == valores[r->variaveis[k]]) return 0;
        }
    }
    return 1;
}

static int64_t objetivo_avaliar(const Objetivo *o, const int64_t *valores) {
    __int128 total = 0;
    for (int i = 0; i < o->ntermos; i++) {
        total += (__int128)valores[o->termos[i].variavel] * o->termos[i].coeficiente;
    }
    return limitar_i64(total);
}

static int melhor_comparar(Solver *s, SolucaoMotor *nova) {
    if (!s->melhor) return 1;
    for (int i = 0; i < s->problema->nobjetivos; i++) {
        int64_t a = s->melhor->objetivos[i];
        int64_t b = nova->objetivos[i];
        if (s->problema->objetivos[i].sentido == 0) {
            if (b < a) return 1;
            if (b > a) return 0;
        } else {
            if (b > a) return 1;
            if (b < a) return 0;
        }
    }
    return 0;
}

static SolucaoMotor *solucao_nova(Solver *s, const int64_t *valores) {
    SolucaoMotor *sol = v_calloc(1, sizeof(SolucaoMotor));
    int n = s->problema->nincognitas;
    sol->nomes = v_malloc(sizeof(char *) * (size_t)(n ? n : 1));
    sol->valores = v_malloc(sizeof(int64_t) * (size_t)(n ? n : 1));
    sol->n = n;
    for (int i = 0; i < n; i++) {
        sol->nomes[i] = v_strdup(s->problema->incognitas[i].nome);
        sol->valores[i] = valores[i];
    }
    int no = s->problema->nobjetivos;
    sol->objetivos = v_malloc(sizeof(int64_t) * (size_t)(no ? no : 1));
    sol->nobjetivos = no;
    for (int i = 0; i < no; i++) {
        sol->objetivos[i] = objetivo_avaliar(&s->problema->objetivos[i], valores);
    }
    return sol;
}

static void registrar_solucao(Solver *s, DominioMotor *doms) {
    int n = s->problema->nincognitas;
    int64_t *valores = v_malloc(sizeof(int64_t) * (size_t)(n ? n : 1));
    for (int i = 0; i < n; i++) {
        int64_t v = 0;
        dominio_motor_fixo(&doms[i], &v);
        valores[i] = v;
    }
    for (int i = 0; i < s->problema->nrestricoes; i++) {
        if (!restricao_satisfeita(&s->problema->restricoes[i], valores)) {
            free(valores);
            return;
        }
    }
    SolucaoMotor *sol = solucao_nova(s, valores);
    free(valores);
    s->solucoes_encontradas++;
    if (s->nsolucoes < 10000) {
        s->solucoes = v_realloc(s->solucoes, sizeof(SolucaoMotor) * (size_t)(s->nsolucoes + 1));
        s->solucoes[s->nsolucoes++] = *sol;
    }
    if (!s->melhor || melhor_comparar(s, sol)) s->melhor = sol;
    if (s->problema->nobjetivos == 0 && !s->problema->todas_solucoes) {
        s->interrupcao = INTERRUPCAO_SOLUCOES;
    }
}

static int podar(Solver *s, DominioMotor *doms) {
    if (!s->melhor || s->problema->nobjetivos == 0) return 0;
    for (int i = 0; i < s->problema->nobjetivos; i++) {
        Objetivo *o = &s->problema->objetivos[i];
        __int128 limite = 0;
        for (int k = 0; k < o->ntermos; k++) {
            int var = (int)o->termos[k].variavel;
            int64_t coef = o->termos[k].coeficiente;
            int64_t lo, hi;
            if (!dominio_minimo(&doms[var], &lo) || !dominio_maximo(&doms[var], &hi)) {
                return 1;
            }
            int64_t escolhido = o->sentido == 0 ? (coef >= 0 ? lo : hi)
                                               : (coef >= 0 ? hi : lo);
            limite += (__int128)escolhido * coef;
        }
        int64_t atual = s->melhor->objetivos[i];
        if (o->sentido == 0) {
            if (limite > (__int128)atual) return 1;
            if (limite < (__int128)atual) return 0;
        } else {
            if (limite < (__int128)atual) return 1;
            if (limite > (__int128)atual) return 0;
        }
    }
    return 0;
}

static void buscar(Solver *s, DominioMotor *doms, int profundidade) {
    if (deve_interromper(s)) return;
    s->nos++;
    if (profundidade > s->profundidade_maxima) s->profundidade_maxima = profundidade;
    if (!propagar(s, doms, -1)) return;
    if (podar(s, doms)) return;

    int escolhida = -1;
    int menor = INT_MAX;
    for (int i = 0; i < s->problema->nincognitas; i++) {
        int t = dominio_motor_tamanho(&doms[i]);
        if (t > 1 && t < menor) {
            menor = t;
            escolhida = i;
        }
    }
    if (escolhida < 0) {
        registrar_solucao(s, doms);
        return;
    }

    int64_t *valores = NULL;
    int n = 0;
    dominio_motor_valores(&doms[escolhida], &valores, &n);
    for (int i = 0; i < n; i++) {
        if (deve_interromper(s)) break;
        DominioMotor *copia = copiar_dominios(s, doms);
        dominio_motor_liberar(&copia[escolhida]);
        copia[escolhida] = dominio_motor_intervalo(valores[i], valores[i]);
        buscar(s, copia, profundidade + 1);
        liberar_dominios(s, copia);
        s->retrocessos++;
        if (s->interrupcao == INTERRUPCAO_SOLUCOES) break;
    }
    free(valores);
}

static Relatorio *relatorio_novo(void) {
    Relatorio *r = v_calloc(1, sizeof(Relatorio));
    r->estado = RES_DESCONHECIDO;
    return r;
}

char *relatorio_resumo(const Relatorio *r) {
    Buf b;
    buf_iniciar(&b);
    if (r && r->solucao) {
        buf_printf(&b, "%s: ", estado_rotulo(r->estado));
        int n = r->solucao->n;
        int *ordem = v_malloc(sizeof(int) * (size_t)(n ? n : 1));
        for (int i = 0; i < n; i++) ordem[i] = i;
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
            if (i) buf_adicionar(&b, ", ");
            buf_printf(&b, "%s=%lld", r->solucao->nomes[idx],
                       (long long)r->solucao->valores[idx]);
        }
        free(ordem);
        buf_printf(&b, " (%llu nós, %d ms)", (unsigned long long)r->estatisticas.nos,
                   r->estatisticas.tempo_ms);
    } else {
        buf_printf(&b, "%s sem solução (%llu nós, %d ms)",
                   r ? estado_rotulo(r->estado) : "Desconhecido",
                   (unsigned long long)(r ? r->estatisticas.nos : 0),
                   r ? r->estatisticas.tempo_ms : 0);
    }
    return buf_terminar(&b);
}

Relatorio *problema_resolver(Problema *p) {
    Relatorio *rel = relatorio_novo();
    if (p->nrestricoes > 0 && p->nincognitas == 0) {
        /* Sem incógnitas: valida as restrições constantes. */
        uint64_t dummy = 0;
        (void)dummy;
    }
    Solver s;
    memset(&s, 0, sizeof(s));
    s.problema = p;
    s.inicio_ms = agora_ms();
    s.limite_ms = p->tem_limite ? p->limite_segundos * 1000.0 : -1;

    s.por_variavel = v_calloc((size_t)(p->nincognitas ? p->nincognitas : 1), sizeof(int *));
    s.npor_variavel = v_calloc((size_t)(p->nincognitas ? p->nincognitas : 1), sizeof(int));
    for (int i = 0; i < p->nrestricoes; i++) {
        Restricao *r = &p->restricoes[i];
        int nv = r->tipo == REST_LINEAR ? r->ntermos : r->nvariaveis;
        for (int k = 0; k < nv; k++) {
            int var = (int)(r->tipo == REST_LINEAR ? r->termos[k].variavel
                                                   : r->variaveis[k]);
            if (var < 0 || var >= p->nincognitas) continue;
            int ja = 0;
            for (int j = 0; j < s.npor_variavel[var]; j++) {
                if (s.por_variavel[var][j] == i) {
                    ja = 1;
                    break;
                }
            }
            if (!ja) {
                s.por_variavel[var] = v_realloc(s.por_variavel[var],
                                                sizeof(int) * (size_t)(s.npor_variavel[var] + 1));
                s.por_variavel[var][s.npor_variavel[var]++] = i;
            }
        }
    }

    DominioMotor *doms = v_malloc(sizeof(DominioMotor) *
                                  (size_t)(p->nincognitas ? p->nincognitas : 1));
    for (int i = 0; i < p->nincognitas; i++) doms[i] = dominio_motor_copiar(&p->incognitas[i].dominio);

    int ok_inicial = propagar(&s, doms, -1);

    if (!ok_inicial) {
        if (s.interrupcao == INTERRUPCAO_TEMPO) {
            rel->estado = RES_TEMPO_ESGOTADO;
        } else if (s.interrupcao == INTERRUPCAO_NOS) {
            rel->estado = RES_LIMITE_DE_NOS;
        } else if (s.interrupcao == INTERRUPCAO_CANCELADO) {
            rel->estado = RES_CANCELADO;
        } else {
            rel->estado = RES_IMPOSSIVEL;
            rel->tem_conflito = 1;
            rel->conflito.n = 2;
            rel->conflito.motivos = v_malloc(sizeof(char *) * 2);
            rel->conflito.motivos[0] = s.conf_motivo ? s.conf_motivo
                : v_strdup("conjunto insatisfazível");
            rel->conflito.motivos[1] = s.conf_restricao
                ? v_formatar("restrição: %s", s.conf_restricao)
                : v_strdup("conjunto de restrições insatisfazível");
        }
        rel->estatisticas.nos = s.nos;
        rel->estatisticas.propagacoes = s.propagacoes;
        rel->estatisticas.retrocessos = s.retrocessos;
        rel->estatisticas.mudancas = s.mudancas;
        rel->estatisticas.tempo_ms = (int)(agora_ms() - s.inicio_ms);
        rel->busca_completa = s.interrupcao == INTERRUPCAO_NENHUMA;
    } else {
        buscar(&s, doms, 0);
        rel->solucao = s.melhor;
        rel->solucoes = s.solucoes;
        rel->nsolucoes = s.nsolucoes;
        rel->estatisticas.nos = s.nos;
        rel->estatisticas.propagacoes = s.propagacoes;
        rel->estatisticas.retrocessos = s.retrocessos;
        rel->estatisticas.mudancas = s.mudancas;
        rel->estatisticas.solucoes_encontradas = s.solucoes_encontradas;
        rel->estatisticas.tempo_ms = (int)(agora_ms() - s.inicio_ms);
        rel->busca_completa = s.interrupcao == INTERRUPCAO_NENHUMA;

        switch (s.interrupcao) {
            case INTERRUPCAO_TEMPO:
                rel->estado = s.melhor ? RES_VIAVEL : RES_TEMPO_ESGOTADO;
                break;
            case INTERRUPCAO_NOS:
                rel->estado = s.melhor ? RES_VIAVEL : RES_LIMITE_DE_NOS;
                break;
            case INTERRUPCAO_CANCELADO:
                rel->estado = s.melhor ? RES_VIAVEL : RES_CANCELADO;
                break;
            case INTERRUPCAO_SOLUCOES:
                rel->estado = RES_VIAVEL;
                break;
            case INTERRUPCAO_NENHUMA:
                if (s.melhor) rel->estado = p->nobjetivos ? RES_OTIMO : RES_VIAVEL;
                else rel->estado = RES_IMPOSSIVEL;
                break;
        }
        rel->prova_otimalidade = (rel->estado == RES_OTIMO) ||
            (rel->estado == RES_VIAVEL && rel->busca_completa && p->nobjetivos == 0);
        if (!s.melhor) {
            rel->tem_conflito = 1;
            rel->conflito.n = 1;
            rel->conflito.motivos = v_malloc(sizeof(char *));
            rel->conflito.motivos[0] = s.conf_motivo ? s.conf_motivo
                : v_strdup("nenhuma atribuição satisfaz todas as restrições");
        }
    }

    liberar_dominios(&s, doms);
    for (int i = 0; i < p->nincognitas; i++) free(s.por_variavel[i]);
    free(s.por_variavel);
    free(s.npor_variavel);
    return rel;
}
