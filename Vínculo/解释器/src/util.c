/* Utilitários de alocação, texto, buffer e diagnóstico. */
#include "vinculo.h"

#include <stdarg.h>
#include <stdlib.h>
#include <string.h>

static void falhar_memoria(void) {
    fputs("erro fatal: memória insuficiente\n", stderr);
    exit(70);
}

void *v_malloc(size_t tamanho) {
    void *p = malloc(tamanho ? tamanho : 1);
    if (!p) falhar_memoria();
    return p;
}

void *v_calloc(size_t n, size_t tamanho) {
    void *p = calloc(n ? n : 1, tamanho ? tamanho : 1);
    if (!p) falhar_memoria();
    return p;
}

void *v_realloc(void *p, size_t tamanho) {
    void *novo = realloc(p, tamanho ? tamanho : 1);
    if (!novo) falhar_memoria();
    return novo;
}

char *v_strdup(const char *s) {
    if (!s) s = "";
    size_t n = strlen(s);
    char *r = v_malloc(n + 1);
    memcpy(r, s, n + 1);
    return r;
}

char *v_strndup(const char *s, size_t n) {
    char *r = v_malloc(n + 1);
    memcpy(r, s, n);
    r[n] = '\0';
    return r;
}

char *v_formatar(const char *formato, ...) {
    va_list args;
    va_start(args, formato);
    va_list copia;
    va_copy(copia, args);
    int n = vsnprintf(NULL, 0, formato, copia);
    va_end(copia);
    if (n < 0) n = 0;
    char *r = v_malloc((size_t)n + 1);
    vsnprintf(r, (size_t)n + 1, formato, args);
    va_end(args);
    return r;
}

void buf_iniciar(Buf *b) {
    b->dados = NULL;
    b->n = 0;
    b->capacidade = 0;
}

static void buf_reservar(Buf *b, size_t extra) {
    size_t necessario = b->n + extra + 1;
    if (necessario <= b->capacidade) return;
    size_t nova = b->capacidade ? b->capacidade : 128;
    while (nova < necessario) nova *= 2;
    b->dados = v_realloc(b->dados, nova);
    b->capacidade = nova;
}

void buf_adicionar_n(Buf *b, const char *texto, size_t n) {
    buf_reservar(b, n);
    if (n) memcpy(b->dados + b->n, texto, n);
    b->n += n;
    b->dados[b->n] = '\0';
}

void buf_adicionar(Buf *b, const char *texto) {
    if (texto) buf_adicionar_n(b, texto, strlen(texto));
}

void buf_adicionar_char(Buf *b, char c) {
    buf_reservar(b, 1);
    b->dados[b->n++] = c;
    b->dados[b->n] = '\0';
}

void buf_printf(Buf *b, const char *formato, ...) {
    va_list args;
    va_start(args, formato);
    va_list copia;
    va_copy(copia, args);
    int n = vsnprintf(NULL, 0, formato, copia);
    va_end(copia);
    if (n < 0) n = 0;
    buf_reservar(b, (size_t)n);
    vsnprintf(b->dados + b->n, (size_t)n + 1, formato, args);
    b->n += (size_t)n;
    va_end(args);
}

char *buf_terminar(Buf *b) {
    buf_reservar(b, 0);
    if (!b->dados) {
        b->dados = v_malloc(1);
        b->dados[0] = '\0';
    }
    return b->dados;
}

void buf_liberar(Buf *b) {
    free(b->dados);
    b->dados = NULL;
    b->n = 0;
    b->capacidade = 0;
}

Trecho trecho_vazio(void) {
    Posicao p = {1, 1, 0};
    Trecho t = {p, p};
    return t;
}

char *trecho_descrever(Trecho t) {
    return v_formatar("linha %d, coluna %d", t.inicio.linha, t.inicio.coluna);
}

void erro_definir(Erro *e, const char *codigo, const char *mensagem, Trecho t) {
    memset(e, 0, sizeof(*e));
    snprintf(e->codigo, sizeof(e->codigo), "%s", codigo ? codigo : "VIN000");
    e->mensagem = v_strdup(mensagem ? mensagem : "erro");
    e->trecho = t;
    e->tem_trecho = 1;
}

void erro_limpar(Erro *e) {
    if (!e) return;
    free(e->mensagem);
    memset(e, 0, sizeof(*e));
}
