/* Interface de linha de comando e REPL do interpretador Vínculo em C. */
#define _POSIX_C_SOURCE 200809L

#include "vinculo.h"

#include <dirent.h>
#include <errno.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static void mostrar_erro(const Erro *e) {
    if (!e || !e->mensagem) return;
    if (e->tem_trecho) {
        fprintf(stderr, "erro[%s] em %s: %s\n", e->codigo, trecho_descrever(e->trecho),
                e->mensagem);
    } else {
        fprintf(stderr, "erro[%s]: %s\n", e->codigo, e->mensagem);
    }
}

static char *ler_arquivo(const char *caminho, Erro *erro) {
    FILE *f = fopen(caminho, "rb");
    if (!f) {
        char *msg = v_formatar("não foi possível ler «%s»: %s", caminho, strerror(errno));
        erro_definir(erro, "VIN901", msg, trecho_vazio());
        free(msg);
        return NULL;
    }
    Buf b;
    buf_iniciar(&b);
    char bloco[8192];
    size_t lido;
    while ((lido = fread(bloco, 1, sizeof(bloco), f)) > 0) {
        buf_adicionar_n(&b, bloco, lido);
    }
    if (ferror(f)) {
        char *msg = v_formatar("não foi possível ler «%s»: %s", caminho, strerror(errno));
        erro_definir(erro, "VIN901", msg, trecho_vazio());
        free(msg);
        fclose(f);
        buf_liberar(&b);
        return NULL;
    }
    fclose(f);
    if (b.dados && memchr(b.dados, '\0', b.n)) {
        erro_definir(erro, "VIN901", "a fonte contém um byte NUL", trecho_vazio());
        buf_liberar(&b);
        return NULL;
    }
    return buf_terminar(&b);
}

static int analisar_texto(const char *texto, const char *nome, Programa *programa, Erro *erro) {
    memset(programa, 0, sizeof(*programa));
    return analisar_programa(texto, nome, programa, erro);
}

static int executar_fonte(const char *texto, const char *nome, Avaliador *a, int mostrar_vazio,
                          int *falhou) {
    Erro erro;
    memset(&erro, 0, sizeof(erro));
    Programa programa;
    if (!analisar_texto(texto, nome, &programa, &erro)) {
        mostrar_erro(&erro);
        *falhou = 1;
        return 0;
    }
    Buf saida;
    buf_iniciar(&saida);
    Erro exec_erro;
    memset(&exec_erro, 0, sizeof(exec_erro));
    int ok = avaliador_executar(a, &programa, &saida, &exec_erro);
    if (saida.n > 0) {
        fwrite(saida.dados, 1, saida.n, stdout);
    } else if (mostrar_vazio && ok) {
        /* silêncio: definições não produzem saída */
    }
    if (!ok) {
        mostrar_erro(&exec_erro);
        *falhou = 1;
    }
    return ok;
}

static int comando_executar(const char *caminho) {
    Erro erro;
    memset(&erro, 0, sizeof(erro));
    char *texto = ler_arquivo(caminho, &erro);
    if (!texto) {
        mostrar_erro(&erro);
        return 0;
    }
    Avaliador *a = avaliador_novo();
    int falhou = 0;
    int ok = executar_fonte(texto, caminho, a, 0, &falhou);
    free(texto);
    return ok && !falhou;
}

static int comando_verificar(const char *caminho) {
    Erro erro;
    memset(&erro, 0, sizeof(erro));
    char *texto = ler_arquivo(caminho, &erro);
    if (!texto) {
        mostrar_erro(&erro);
        return 0;
    }
    Programa programa;
    if (!analisar_texto(texto, caminho, &programa, &erro)) {
        mostrar_erro(&erro);
        free(texto);
        return 0;
    }
    printf("verificação concluída sem erros: %s\n", caminho);
    free(texto);
    return 1;
}

static char *formatar_fonte(const char *fonte) {
    Buf b;
    buf_iniciar(&b);
    const char *p = fonte;
    while (*p) {
        const char *fim = p;
        while (*fim && *fim != '\n' && *fim != '\r') fim++;
        const char *ultimo = fim;
        while (ultimo > p && (ultimo[-1] == ' ' || ultimo[-1] == '\t')) ultimo--;
        buf_adicionar_n(&b, p, (size_t)(ultimo - p));
        buf_adicionar_char(&b, '\n');
        if (*fim == '\r' && fim[1] == '\n') fim++;
        if (*fim) fim++;
        p = fim;
    }
    /* Remove linhas finais em branco, mantendo exatamente uma quebra. */
    while (b.n > 1 && b.dados[b.n - 1] == '\n' && b.dados[b.n - 2] == '\n') {
        b.n--;
        b.dados[b.n] = '\0';
    }
    if (b.n == 0) buf_adicionar_char(&b, '\n');
    return buf_terminar(&b);
}

static int comando_formatar(const char *caminho, int escrever, int conferir) {
    Erro erro;
    memset(&erro, 0, sizeof(erro));
    char *texto = ler_arquivo(caminho, &erro);
    if (!texto) {
        mostrar_erro(&erro);
        return 0;
    }
    char *formatado = formatar_fonte(texto);
    if (conferir) {
        if (strcmp(texto, formatado) != 0) {
            fprintf(stderr, "arquivo não está formatado: %s\n", caminho);
            free(texto);
            free(formatado);
            return 0;
        }
        printf("formatação correta: %s\n", caminho);
        free(texto);
        free(formatado);
        return 1;
    }
    if (escrever) {
        FILE *f = fopen(caminho, "wb");
        if (!f) {
            fprintf(stderr, "erro[VIN903]: não foi possível escrever «%s»: %s\n", caminho,
                    strerror(errno));
            free(texto);
            free(formatado);
            return 0;
        }
        fwrite(formatado, 1, strlen(formatado), f);
        fclose(f);
        printf("arquivo formatado: %s\n", caminho);
    } else {
        fputs(formatado, stdout);
    }
    free(texto);
    free(formatado);
    return 1;
}

/* ------------------------------------------------------------------ */
/* Testes                                                              */
/* ------------------------------------------------------------------ */

typedef struct {
    char **caminhos;
    int n;
    int capacidade;
} ListaCaminhos;

static void lista_adicionar(ListaCaminhos *l, char *caminho) {
    if (l->n == l->capacidade) {
        l->capacidade = l->capacidade ? l->capacidade * 2 : 16;
        l->caminhos = v_realloc(l->caminhos, sizeof(char *) * (size_t)l->capacidade);
    }
    l->caminhos[l->n++] = caminho;
}

static int termina_com(const char *s, const char *sufixo) {
    size_t n = strlen(s);
    size_t m = strlen(sufixo);
    return n >= m && strcmp(s + n - m, sufixo) == 0;
}

static void coletar_vin(const char *raiz, ListaCaminhos *lista) {
    struct stat st;
    if (stat(raiz, &st) != 0) return;
    if (S_ISREG(st.st_mode)) {
        if (termina_com(raiz, ".vin")) lista_adicionar(lista, v_strdup(raiz));
        return;
    }
    if (!S_ISDIR(st.st_mode)) return;
    DIR *dir = opendir(raiz);
    if (!dir) return;
    struct dirent *entrada;
    while ((entrada = readdir(dir)) != NULL) {
        if (strcmp(entrada->d_name, ".") == 0 || strcmp(entrada->d_name, "..") == 0) continue;
        char *filho = v_formatar("%s/%s", raiz, entrada->d_name);
        coletar_vin(filho, lista);
    }
    closedir(dir);
}

static int comparar_caminhos(const void *a, const void *b) {
    const char *x = *(const char *const *)a;
    const char *y = *(const char *const *)b;
    return strcmp(x, y);
}

static int comando_testar(const char *raiz) {
    ListaCaminhos lista;
    memset(&lista, 0, sizeof(lista));
    coletar_vin(raiz, &lista);
    if (lista.n == 0) {
        fprintf(stderr, "erro[VIN904]: diretório de testes inexistente ou vazio: %s\n", raiz);
        return 0;
    }
    qsort(lista.caminhos, (size_t)lista.n, sizeof(char *), comparar_caminhos);
    int falhas = 0;
    for (int i = 0; i < lista.n; i++) {
        Erro erro;
        memset(&erro, 0, sizeof(erro));
        char *texto = ler_arquivo(lista.caminhos[i], &erro);
        if (!texto) {
            printf("falha %s: %s\n", lista.caminhos[i], erro.mensagem ? erro.mensagem : "leitura");
            falhas++;
            continue;
        }
        Programa programa;
        if (!analisar_texto(texto, lista.caminhos[i], &programa, &erro)) {
            printf("falha %s: erro de análise\n", lista.caminhos[i]);
            falhas++;
            free(texto);
            continue;
        }
        Avaliador *a = avaliador_novo();
        Buf saida;
        buf_iniciar(&saida);
        Erro exec_erro;
        memset(&exec_erro, 0, sizeof(exec_erro));
        int ok = avaliador_executar(a, &programa, &saida, &exec_erro);
        if (ok) {
            /* Se existir um arquivo .esperado irmão, compara a saída exata. */
            size_t n = strlen(lista.caminhos[i]);
            char *esperado_caminho = v_malloc(n + 16);
            snprintf(esperado_caminho, n + 16, "%s", lista.caminhos[i]);
            char *ponto = strrchr(esperado_caminho, '.');
            if (ponto) strcpy(ponto, ".esperado");
            Erro erro_esperado;
            memset(&erro_esperado, 0, sizeof(erro_esperado));
            char *esperado = ler_arquivo(esperado_caminho, &erro_esperado);
            if (esperado) {
                if (strcmp(esperado, saida.dados ? saida.dados : "") != 0) {
                    printf("falha %s: saída diferente de %s\n", lista.caminhos[i],
                           esperado_caminho);
                    falhas++;
                } else {
                    printf("ok    %s\n", lista.caminhos[i]);
                }
                free(esperado);
            } else {
                printf("ok    %s\n", lista.caminhos[i]);
            }
            free(esperado_caminho);
        } else {
            printf("falha %s: %s\n", lista.caminhos[i],
                   exec_erro.mensagem ? exec_erro.mensagem : "erro");
            falhas++;
        }
        buf_liberar(&saida);
        free(texto);
    }
    printf("%d testes, %d falhas\n", lista.n, falhas);
    return falhas == 0;
}

/* ------------------------------------------------------------------ */
/* Ajuda                                                               */
/* ------------------------------------------------------------------ */

static void imprimir_ajuda(void) {
    printf(
        "Vínculo C %s — interpretador autónomo em C11\n"
        "\n"
        "Uso:\n"
        "  vinculo                         inicia o modo interativo (REPL)\n"
        "  vinculo repl                    força o modo interativo\n"
        "  vinculo executar <arquivo.vin>  executa o programa\n"
        "  vinculo verificar <arquivo.vin> análise léxica e sintática\n"
        "  vinculo consultar <arquivo>     executa e mostra consultas relacionais\n"
        "  vinculo resolver <arquivo>      executa procuras e relata o estado\n"
        "  vinculo explicar <arquivo>      executa e mostra conflitos\n"
        "  vinculo formatar <arquivo>      normaliza o código-fonte\n"
        "  vinculo testar [diretório]      executa arquivos .vin de teste\n"
        "  vinculo versão                  mostra a versão\n"
        "  vinculo ajuda                   mostra esta ajuda\n"
        "\n"
        "Também é possível passar diretamente um arquivo .vin.\n"
        "Operadores ASCII: + - * / %% ^ >= <= != == <-\n"
        "Textos usam «...» ou \"...\"; blocos usam «...» em várias linhas.\n",
        VINCULO_VERSAO);
}

static char *diretorio_executavel(void) {
#ifdef __APPLE__
    char caminho[4096];
    uint32_t tamanho = sizeof(caminho);
    if (_NSGetExecutablePath(caminho, &tamanho) != 0) return v_strdup(".");
#else
    char caminho[4096];
    ssize_t n = readlink("/proc/self/exe", caminho, sizeof(caminho) - 1);
    if (n <= 0) return v_strdup(".");
    caminho[n] = '\0';
#endif
    char resolvido[4096];
    if (!realpath(caminho, resolvido)) return v_strdup(".");
    char *barra = strrchr(resolvido, '/');
    if (barra) *barra = '\0';
    return v_strdup(resolvido);
}

static void imprimir_ajuda_repl(void) {
    printf(
        "Comandos do modo interativo:\n"
        "  ajuda, :ajuda        mostra esta ajuda\n"
        "  sair, :sair          encerra o interpretador\n"
        "  carregar <arquivo>   executa um arquivo .vin no ambiente atual\n"
        "  exemplos             lista os exemplos incluídos\n"
        "  exemplo <nome>       executa um exemplo incluído (ola, procura, ...)\n"
        "  verificar <arquivo>  analisa um arquivo sem executar\n"
        "  reiniciar, :limpar   apaga definições e recomeça\n"
        "  versao               mostra a versão\n"
        "\n"
        "Qualquer outra linha é código Vínculo. Para blocos «...», a linha\n"
        "continua até os delimitadores fecharem.\n");
}

/* ------------------------------------------------------------------ */
/* REPL                                                                */
/* ------------------------------------------------------------------ */

static int contar_delimitadores(const char *linha) {
    int profundidade = 0;
    int aspas = 0;
    for (size_t i = 0; linha[i]; i++) {
        unsigned char c = (unsigned char)linha[i];
        if (c == '"' && (i == 0 || linha[i - 1] != '\\')) aspas = !aspas;
        if (aspas) continue;
        if (c == 0xC2 && (unsigned char)linha[i + 1] == 0xAB) {
            profundidade++;
            i++;
        } else if (c == 0xC2 && (unsigned char)linha[i + 1] == 0xBB) {
            if (profundidade > 0) profundidade--;
            i++;
        }
    }
    return profundidade;
}

static int ler_linha(char **linha, size_t *cap) {
    ssize_t n = getline(linha, cap, stdin);
    if (n < 0) return 0;
    if (n > 0 && (*linha)[n - 1] == '\n') (*linha)[n - 1] = '\0';
    return 1;
}

static int repl(void) {
    Avaliador *a = avaliador_novo();
    char *linha = NULL;
    size_t cap = 0;
    int interativo = isatty(fileno(stdin));
    int houve_erro = 0;
    if (interativo) {
        printf("Vínculo C %s — interpretador autónomo em C11\n", VINCULO_VERSAO);
        printf("Digite «ajuda» para comandos e «sair» para encerrar.\n\n");
    }
    for (;;) {
        if (interativo) {
            printf("vinculo> ");
            fflush(stdout);
        }
        if (!ler_linha(&linha, &cap)) {
            if (interativo) printf("\n");
            break;
        }
        char *inicio = linha;
        while (*inicio == ' ' || *inicio == '\t') inicio++;
        char *fim = inicio + strlen(inicio);
        while (fim > inicio && (fim[-1] == ' ' || fim[-1] == '\t' || fim[-1] == '\r')) fim--;
        *fim = '\0';
        if (!*inicio) continue;
        if (strcmp(inicio, "sair") == 0 || strcmp(inicio, ":sair") == 0 ||
            strcmp(inicio, "quit") == 0 || strcmp(inicio, "exit") == 0) {
            break;
        }
        if (strcmp(inicio, "ajuda") == 0 || strcmp(inicio, ":ajuda") == 0) {
            imprimir_ajuda_repl();
            continue;
        }
        if (strcmp(inicio, "versao") == 0 || strcmp(inicio, "versão") == 0 ||
            strcmp(inicio, ":versao") == 0) {
            printf("Vínculo C %s (interpretador em C11, sem dependências de acolhimento)\n",
                   VINCULO_VERSAO);
            continue;
        }
        if (strcmp(inicio, "reiniciar") == 0 || strcmp(inicio, ":limpar") == 0 ||
            strcmp(inicio, "limpar") == 0) {
            avaliador_reiniciar(a);
            printf("ambiente reiniciado.\n");
            continue;
        }
        if (strcmp(inicio, "exemplos") == 0) {
            char *dir = diretorio_executavel();
            printf("Exemplos em %s/exemplos:\n", dir);
            printf("  ola.vin  aritmetica.vin  decimais.vin  procedimento.vin  procura.vin\n");
            printf("Use «exemplo ola» ou «carregar <caminho>».\n");
            free(dir);
            continue;
        }
        if (strncmp(inicio, "exemplo ", 8) == 0) {
            char *nome = inicio + 8;
            while (*nome == ' ') nome++;
            char *dir = diretorio_executavel();
            char *caminho = v_formatar("%s/exemplos/%s%s", dir, nome,
                                       termina_com(nome, ".vin") ? "" : ".vin");
            Erro erro;
            memset(&erro, 0, sizeof(erro));
            char *texto = ler_arquivo(caminho, &erro);
            if (!texto) {
                mostrar_erro(&erro);
                houve_erro = 1;
            } else {
                int falhou = 0;
                if (!executar_fonte(texto, caminho, a, 0, &falhou) || falhou) houve_erro = 1;
                free(texto);
            }
            free(dir);
            free(caminho);
            continue;
        }
        if (strncmp(inicio, "carregar ", 9) == 0 || strncmp(inicio, "executar ", 9) == 0 ||
            strncmp(inicio, "abrir ", 6) == 0) {
            char *caminho = strchr(inicio, ' ');
            if (caminho) {
                while (*caminho == ' ') caminho++;
                Erro erro;
                memset(&erro, 0, sizeof(erro));
                char *texto = ler_arquivo(caminho, &erro);
                if (!texto) {
                    mostrar_erro(&erro);
                    houve_erro = 1;
                } else {
                    int falhou = 0;
                    if (!executar_fonte(texto, caminho, a, 0, &falhou) || falhou) houve_erro = 1;
                    free(texto);
                }
            }
            continue;
        }
        if (strncmp(inicio, "verificar ", 10) == 0) {
            char *caminho = inicio + 10;
            while (*caminho == ' ') caminho++;
            Erro erro;
            memset(&erro, 0, sizeof(erro));
            char *texto = ler_arquivo(caminho, &erro);
            if (!texto) {
                mostrar_erro(&erro);
                houve_erro = 1;
            } else {
                Programa programa;
                if (!analisar_texto(texto, caminho, &programa, &erro)) {
                    mostrar_erro(&erro);
                    houve_erro = 1;
                } else {
                    printf("verificação concluída sem erros: %s\n", caminho);
                }
                free(texto);
            }
            continue;
        }

        /* Acumula linhas até os blocos «» fecharem. */
        Buf fonte;
        buf_iniciar(&fonte);
        buf_adicionar(&fonte, inicio);
        buf_adicionar_char(&fonte, '\n');
        while (contar_delimitadores(buf_terminar(&fonte)) > 0) {
            if (interativo) {
                printf("   ...> ");
                fflush(stdout);
            }
            if (!ler_linha(&linha, &cap)) break;
            char *continua = linha;
            while (*continua == ' ' || *continua == '\t') continua++;
            char *f = continua + strlen(continua);
            while (f > continua && (f[-1] == '\r' || f[-1] == '\t')) f--;
            *f = '\0';
            buf_adicionar(&fonte, continua);
            buf_adicionar_char(&fonte, '\n');
        }
        int falhou = 0;
        if (!executar_fonte(buf_terminar(&fonte), "<repl>", a, 0, &falhou) || falhou) {
            houve_erro = 1;
        }
        buf_liberar(&fonte);
    }
    free(linha);
    if (interativo) {
        printf("\nPressione Enter para encerrar...");
        fflush(stdout);
        int c;
        while ((c = getchar()) != '\n' && c != EOF) {
        }
    }
    return houve_erro ? 1 : 0;
}

/* ------------------------------------------------------------------ */
/* Entrada                                                             */
/* ------------------------------------------------------------------ */

int principal(int argc, char **argv) {
    if (argc <= 1) {
        return repl();
    }
    const char *comando = argv[1];
    if (strcmp(comando, "repl") == 0 || strcmp(comando, "interativo") == 0) {
        return repl();
    }
    if (strcmp(comando, "ajuda") == 0 || strcmp(comando, "help") == 0 ||
        strcmp(comando, "-h") == 0 || strcmp(comando, "--ajuda") == 0) {
        imprimir_ajuda();
        return 0;
    }
    if (strcmp(comando, "versão") == 0 || strcmp(comando, "versao") == 0 ||
        strcmp(comando, "version") == 0 || strcmp(comando, "--versão") == 0) {
        printf("Vínculo C %s (interpretador autónomo em C11, sem dependências externas)\n",
               VINCULO_VERSAO);
        return 0;
    }
    if (strcmp(comando, "executar") == 0 || strcmp(comando, "rodar") == 0 ||
        strcmp(comando, "consultar") == 0 || strcmp(comando, "resolver") == 0 ||
        strcmp(comando, "explicar") == 0) {
        if (argc < 3) {
            fprintf(stderr, "erro[VIN902]: informe o arquivo .vin\n");
            return 1;
        }
        return comando_executar(argv[2]) ? 0 : 1;
    }
    if (strcmp(comando, "verificar") == 0) {
        if (argc < 3) {
            fprintf(stderr, "erro[VIN902]: informe o arquivo .vin\n");
            return 1;
        }
        return comando_verificar(argv[2]) ? 0 : 1;
    }
    if (strcmp(comando, "formatar") == 0) {
        if (argc < 3) {
            fprintf(stderr, "erro[VIN902]: informe o arquivo .vin\n");
            return 1;
        }
        int escrever = 0, conferir = 0;
        for (int i = 3; i < argc; i++) {
            if (strcmp(argv[i], "--escrever") == 0 || strcmp(argv[i], "-w") == 0) escrever = 1;
            if (strcmp(argv[i], "--conferir") == 0) conferir = 1;
        }
        return comando_formatar(argv[2], escrever, conferir) ? 0 : 1;
    }
    if (strcmp(comando, "testar") == 0) {
        const char *raiz = argc >= 3 ? argv[2] : "testes";
        return comando_testar(raiz) ? 0 : 1;
    }
    if (termina_com(comando, ".vin")) {
        return comando_executar(comando) ? 0 : 1;
    }
    fprintf(stderr, "erro[VIN900]: comando desconhecido «%s»\n", comando);
    fprintf(stderr, "execute «vinculo ajuda» para ver os comandos disponíveis\n");
    return 1;
}

int main(int argc, char **argv) {
    return principal(argc, argv);
}
