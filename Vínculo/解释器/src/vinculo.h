/*
 * Vínculo — interpretador autónomo em C11.
 *
 * Este cabeçalho declara a linguagem, a árvore sintática, os valores, o
 * avaliador e o motor finito de restrições. Não há dependência de Rust,
 * de bibliotecas externas nem de scripts de acolhimento.
 */
#ifndef VINCULO_H
#define VINCULO_H

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#define VINCULO_VERSAO "0.1.0"
#define ESCALA_DECIMAL 10000

/* ------------------------------------------------------------------ */
/* Utilitários                                                         */
/* ------------------------------------------------------------------ */

void *v_malloc(size_t tamanho);
void *v_calloc(size_t n, size_t tamanho);
void *v_realloc(void *p, size_t tamanho);
char *v_strdup(const char *s);
char *v_strndup(const char *s, size_t n);
char *v_formatar(const char *formato, ...);

typedef struct {
    char *dados;
    size_t n;
    size_t capacidade;
} Buf;

void buf_iniciar(Buf *b);
void buf_adicionar(Buf *b, const char *texto);
void buf_adicionar_n(Buf *b, const char *texto, size_t n);
void buf_adicionar_char(Buf *b, char c);
void buf_printf(Buf *b, const char *formato, ...);
char *buf_terminar(Buf *b);
void buf_liberar(Buf *b);

typedef struct {
    int linha;
    int coluna;
    size_t deslocamento;
} Posicao;

typedef struct {
    Posicao inicio;
    Posicao fim;
} Trecho;

Trecho trecho_vazio(void);
char *trecho_descrever(Trecho t);

typedef struct {
    char codigo[8];
    char *mensagem;
    Trecho trecho;
    int tem_trecho;
} Erro;

void erro_definir(Erro *e, const char *codigo, const char *mensagem, Trecho t);
void erro_limpar(Erro *e);

/* ------------------------------------------------------------------ */
/* Decimal de ponto fixo 10^4                                          */
/* ------------------------------------------------------------------ */

typedef __int128 Decimal;

#define DECIMAL_ZERO ((Decimal)0)
#define DECIMAL_UM ((Decimal)ESCALA_DECIMAL)

int decimal_parse(const char *texto, Decimal *saida);
char *decimal_formatar(Decimal d);
int decimal_somar(Decimal a, Decimal b, Decimal *r);
int decimal_subtrair(Decimal a, Decimal b, Decimal *r);
int decimal_multiplicar(Decimal a, Decimal b, Decimal *r);
int decimal_dividir(Decimal a, Decimal b, Decimal *r);
Decimal decimal_arredondar(Decimal d, int casas);

/* ------------------------------------------------------------------ */
/* Léxico                                                              */
/* ------------------------------------------------------------------ */

typedef enum {
    TOK_IDENT,
    TOK_INTEIRO,
    TOK_DECIMAL,
    TOK_TEXTO,
    TOK_BLOCO,
    TOK_SEPARADOR,
    TOK_PONTO,
    TOK_VIRGULA,
    TOK_DOIS_PONTOS,
    TOK_ATRIBUICAO,
    TOK_IGUALDADE,
    TOK_SETA,
    TOK_ABRE_ANGULAR,
    TOK_FECHA_ANGULAR,
    TOK_ABRE_PARENTESE,
    TOK_FECHA_PARENTESE,
    TOK_ABRE_COLCHETE,
    TOK_FECHA_COLCHETE,
    TOK_ABRE_CHAVE,
    TOK_FECHA_CHAVE,
    TOK_MAIS,
    TOK_MENOS,
    TOK_VEZES,
    TOK_DIVIDIR,
    TOK_RESTO,
    TOK_POTENCIA,
    TOK_MAIOR,
    TOK_MENOR,
    TOK_MAIOR_IGUAL,
    TOK_MENOR_IGUAL,
    TOK_DIFERENTE,
    TOK_INTERROGACAO,
    TOK_FIM
} TokenTipo;

typedef struct {
    TokenTipo tipo;
    char *texto;
    int64_t inteiro;
    Decimal decimal;
    int linha;
    int coluna;
} Token;

const char *token_descrever(const Token *t);
int lexar(const char *fonte, const char *nome, Token **saida, int *n, Erro *erro);

/* ------------------------------------------------------------------ */
/* Árvore sintática                                                    */
/* ------------------------------------------------------------------ */

typedef enum {
    TIPO_INTEIRO,
    TIPO_NATURAL,
    TIPO_DECIMAL,
    TIPO_REAL,
    TIPO_TEXTO,
    TIPO_CARACTERE,
    TIPO_LOGICO,
    TIPO_LISTA,
    TIPO_CONJUNTO,
    TIPO_MAPA,
    TIPO_TUPLA,
    TIPO_OPCIONAL,
    TIPO_RESULTADO,
    TIPO_NOME
} TipoTipo;

typedef struct Tipo Tipo;
struct Tipo {
    TipoTipo tipo;
    char *nome;
    Tipo *a;
    Tipo *b;
    Tipo **itens;
    int nitens;
};

Tipo *tipo_novo(TipoTipo t);
char *tipo_rotulo(const Tipo *t);

typedef enum {
    E_INTEIRO,
    E_DECIMAL,
    E_TEXTO,
    E_LOGICO,
    E_NULO,
    E_VARIAVEL,
    E_DESCONHECIDA,
    E_LISTA,
    E_TUPLA,
    E_MEMBRO,
    E_CHAMADA,
    E_CHAMADA_RELACAO,
    E_BINARIO,
    E_UNARIO,
    E_PROCURA,
    E_SE,
    E_BLOCO
} ExprTipo;

typedef enum {
    OP_SOMA,
    OP_SUBTRACAO,
    OP_MULTIPLICACAO,
    OP_DIVISAO,
    OP_RESTO,
    OP_POTENCIA,
    OP_IGUAL,
    OP_DIFERENTE,
    OP_MENOR,
    OP_MENOR_IGUAL,
    OP_MAIOR,
    OP_MAIOR_IGUAL,
    OP_E,
    OP_OU
} OperadorBinario;

typedef enum { OPU_NEGACAO, OPU_NAO } OperadorUnario;

typedef struct Expr Expr;
typedef struct Stmt Stmt;

typedef enum { DOM_INTERVALO, DOM_CONJUNTO } DominioTipo;

typedef struct {
    DominioTipo tipo;
    Expr *minimo;
    Expr *maximo;
    Expr **valores;
    int nvalores;
} DominioAst;

typedef struct {
    int sentido; /* 0 minimizar, 1 maximizar */
    Expr *expressao;
} ObjetivoAst;

typedef struct {
    char **variaveis;
    int nvariaveis;
    DominioAst dominio;
    Expr **restricoes;
    int nrestricoes;
    ObjetivoAst *objetivos;
    int nobjetivos;
    int entrega; /* 0 soluções, 1 melhor solução */
    int tem_limite;
    double limite_segundos;
} Procura;

struct Expr {
    ExprTipo tipo;
    Trecho trecho;
    union {
        int64_t inteiro;
        Decimal decimal;
        char *texto;
        int logico;
        char *nome;
        struct {
            Expr **itens;
            int n;
        } lista;
        struct {
            Expr *objeto;
            char *campo;
        } membro;
        struct {
            Expr *funcao;
            Expr **argumentos;
            int n;
        } chamada;
        struct {
            char *nome;
            Expr **argumentos;
            int n;
        } chamada_relacao;
        struct {
            Expr *esquerda;
            Expr *direita;
            OperadorBinario operador;
        } binario;
        struct {
            Expr *operando;
            OperadorUnario operador;
        } unario;
        Procura *procura;
        struct {
            Expr *condicao;
            Expr *entao;
            Expr *senao;
        } se;
        Expr *bloco;
    } u;
};

typedef struct {
    char *nome;
    Tipo *tipo;
    int unico;
    int obrigatorio;
    Expr *padrao;
    Trecho trecho;
} Campo;

typedef struct {
    char *nome;
    Tipo *tipo;
    Trecho trecho;
} Parametro;

typedef struct {
    char *nome;
    Parametro *recebe;
    int nrecebe;
    Tipo *produz;
    Trecho trecho;
} Acesso;

typedef struct {
    char *estado;
    Stmt **corpo;
    int ncorpo;
    Trecho trecho;
} CasoResultado;

typedef enum {
    S_VALOR,
    S_ATRIBUIR,
    S_REVELAR,
    S_DEVOLVER,
    S_SE,
    S_ENQUANTO,
    S_PARA,
    S_PROCURAR,
    S_EXAMINAR,
    S_EXPRESSAO,
    S_INICIAR_TRANSACAO,
    S_CONFIRMAR_TRANSACAO,
    S_REVERTER_TRANSACAO
} StmtTipo;

struct Stmt {
    StmtTipo tipo;
    Trecho trecho;
    union {
        struct {
            char *nome;
            Tipo *tipo_declarado;
            Expr *valor;
        } valor;
        struct {
            Expr *alvo;
            Expr *valor;
        } atribuir;
        Expr *revelar;
        Expr *devolver;
        struct {
            Expr *condicao;
            Stmt **entao;
            int nentao;
            Stmt **senao;
            int nsenao;
        } se;
        struct {
            Expr *condicao;
            Stmt **corpo;
            int ncorpo;
        } enquanto;
        struct {
            char *variavel;
            Expr *colecao;
            Stmt **corpo;
            int ncorpo;
        } para;
        Procura *procura;
        struct {
            Expr *resultado;
            CasoResultado *casos;
            int ncasos;
        } examinar;
        Expr *expressao;
    } u;
};

typedef enum {
    I_FATO,
    I_VALOR,
    I_REVELAR,
    I_ENTIDADE,
    I_RELACAO,
    I_CONSULTAR,
    I_INCOGNITA,
    I_CONTRATO,
    I_PROCEDIMENTO,
    I_OPERACAO,
    I_PROCURAR,
    I_EXAMINAR,
    I_TABELA,
    I_SERVICO,
    I_INTERFACE
} ItemTipo;

typedef struct {
    ItemTipo tipo;
    Trecho trecho;
    char *nome;
    Tipo *tipo_declarado;
    Expr *valor;
    Expr **argumentos;
    int nargumentos;
    Campo *campos;
    int ncampos;
    Expr **invariantes;
    int ninvariantes;
    Parametro *parametros;
    int nparametros;
    Tipo *retorno;
    Stmt **corpo;
    int ncorpo;
    DominioAst dominio;
    Procura *procura;
    CasoResultado *casos;
    int ncasos;
    Acesso *acessos;
    int nacessos;
    Expr **exigencias;
    int nexigencias;
    Expr **garantias;
    int ngarantias;
} Item;

typedef struct {
    Item **itens;
    int nitens;
} Programa;

int analisar_programa(const char *fonte, const char *nome, Programa *programa, Erro *erro);

/* ------------------------------------------------------------------ */
/* Valores                                                             */
/* ------------------------------------------------------------------ */

struct Relatorio;

typedef enum {
    V_INTEIRO,
    V_DECIMAL,
    V_REAL,
    V_TEXTO,
    V_CARACTERE,
    V_LOGICO,
    V_LISTA,
    V_TUPLA,
    V_MAPA,
    V_REGISTRO,
    V_RESOLUCAO,
    V_NULO
} ValorTipo;

typedef struct Valor Valor;

typedef struct {
    char *chave;
    Valor *valor;
} ParValor;

struct Valor {
    ValorTipo tipo;
    union {
        int64_t inteiro;
        Decimal decimal;
        double real;
        char *texto;
        int logico;
        struct {
            Valor **itens;
            int n;
        } lista;
        struct {
            ParValor *itens;
            int n;
            int capacidade;
        } mapa;
        struct Relatorio *resolucao;
    } u;
};

Valor *valor_novo_inteiro(int64_t v);
Valor *valor_novo_decimal(Decimal d);
Valor *valor_novo_real(double v);
Valor *valor_novo_texto(const char *s);
Valor *valor_novo_caractere(const char *utf8);
Valor *valor_novo_logico(int v);
Valor *valor_novo_nulo(void);
Valor *valor_novo_lista(Valor **itens, int n, int eh_tupla);
Valor *valor_novo_mapa(void);
Valor *valor_novo_registro(void);
Valor *valor_novo_resolucao(struct Relatorio *r);
void valor_mapa_definir(Valor *mapa, const char *chave, Valor *v);
Valor *valor_mapa_obter(Valor *mapa, const char *chave);
const char *valor_tipo_nome(const Valor *v);
char *valor_exibir(const Valor *v);
char *valor_json(const Valor *v);
int valor_igual(const Valor *a, const Valor *b);
int valor_comparar(const Valor *a, const Valor *b, int64_t *resultado);
int valor_para_inteiro(const Valor *v, int64_t *saida);
int valor_para_logico(const Valor *v, int *saida);
int valor_para_decimal(const Valor *v, Decimal *saida);
int valor_para_real(const Valor *v, double *saida);

int utf8_contar(const char *texto);
int utf8_proximo(const char *texto, size_t *pos, char *saida, size_t tamanho);

/* ------------------------------------------------------------------ */
/* Motor finito de restrições                                          */
/* ------------------------------------------------------------------ */

typedef enum {
    RES_OTIMO,
    RES_VIAVEL,
    RES_IMPOSSIVEL,
    RES_DESCONHECIDO,
    RES_TEMPO_ESGOTADO,
    RES_LIMITE_DE_NOS,
    RES_CANCELADO
} EstadoResolucao;

typedef enum {
    DOM_MOTOR_INTERVALO,
    DOM_MOTOR_CONJUNTO
} DominioMotorTipo;

typedef struct {
    DominioMotorTipo tipo;
    int64_t minimo;
    int64_t maximo;
    int64_t *valores;
    int n;
    int capacidade;
} DominioMotor;

typedef struct {
    int64_t variavel;
    int64_t coeficiente;
} Termo;

typedef enum {
    REST_LINEAR,
    REST_TODOS_DIFERENTES
} RestricaoTipo;

typedef enum {
    ROP_IGUAL,
    ROP_DIFERENTE,
    ROP_MENOR,
    ROP_MENOR_OU_IGUAL,
    ROP_MAIOR,
    ROP_MAIOR_OU_IGUAL
} OperadorRestricao;

typedef struct {
    RestricaoTipo tipo;
    Termo *termos;
    int ntermos;
    OperadorRestricao operador;
    int64_t lado_direito;
    int64_t *variaveis;
    int nvariaveis;
    char *rotulo;
} Restricao;

typedef struct {
    char *nome;
    DominioMotor dominio;
} Incognita;

typedef struct {
    Termo *termos;
    int ntermos;
    int sentido; /* 0 minimizar, 1 maximizar */
    char *rotulo;
} Objetivo;

typedef struct {
    Incognita *incognitas;
    int nincognitas;
    Restricao *restricoes;
    int nrestricoes;
    Objetivo *objetivos;
    int nobjetivos;
    int todas_solucoes;
    int tem_limite;
    double limite_segundos;
} Problema;

typedef struct {
    char **nomes;
    int n;
    int64_t *valores;
    int64_t *objetivos;
    int nobjetivos;
} SolucaoMotor;

typedef struct {
    uint64_t nos;
    uint64_t retrocessos;
    uint64_t propagacoes;
    uint64_t mudancas;
    uint64_t solucoes_encontradas;
    int tempo_ms;
} Estatisticas;

typedef struct {
    char **motivos;
    int n;
} Conflito;

typedef struct Relatorio {
    EstadoResolucao estado;
    SolucaoMotor *solucao;
    SolucaoMotor *solucoes;
    int nsolucoes;
    Estatisticas estatisticas;
    Conflito conflito;
    int tem_conflito;
    int prova_otimalidade;
    int busca_completa;
} Relatorio;

DominioMotor dominio_motor_intervalo(int64_t minimo, int64_t maximo);
DominioMotor dominio_motor_conjunto(const int64_t *valores, int n);
DominioMotor dominio_motor_copiar(const DominioMotor *d);
void dominio_motor_liberar(DominioMotor *d);
int dominio_motor_tamanho(const DominioMotor *d);
int dominio_motor_fixo(const DominioMotor *d, int64_t *saida);
int dominio_motor_valores(const DominioMotor *d, int64_t **saida, int *n);

Problema *problema_novo(void);
int problema_incognita(Problema *p, const char *nome, DominioMotor d);
void problema_restricao_linear(Problema *p, Termo *termos, int n,
                               OperadorRestricao op, int64_t rhs, const char *rotulo);
void problema_todos_diferentes(Problema *p, int64_t *vars, int n, const char *rotulo);
void problema_objetivo(Problema *p, Termo *termos, int n, int sentido, const char *rotulo);
Relatorio *problema_resolver(Problema *p);
const char *estado_rotulo(EstadoResolucao e);
char *relatorio_resumo(const Relatorio *r);

/* ------------------------------------------------------------------ */
/* Avaliador                                                           */
/* ------------------------------------------------------------------ */

typedef struct Avaliador Avaliador;

Avaliador *avaliador_novo(void);
void avaliador_reiniciar(Avaliador *a);
int avaliador_executar(Avaliador *a, const Programa *programa, Buf *saida, Erro *erro);

/* Entrada de linha de comando. */
int principal(int argc, char **argv);

#endif /* VINCULO_H */
