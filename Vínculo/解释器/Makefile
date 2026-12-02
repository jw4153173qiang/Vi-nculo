# Vínculo C — build direto, sem script de terceiros.
CC      ?= clang
CFLAGS  ?= -std=c11 -O2 -Wall -Wextra -Wno-unused-parameter
LDLIBS  ?= -lm
FONTES  = src/util.c src/decimal.c src/lexico.c src/parser.c src/valor.c \
          src/motor.c src/avaliador.c src/principal.c
ALVO    = vinculo

$(ALVO): $(FONTES) src/vinculo.h
	$(CC) $(CFLAGS) -o $(ALVO) $(FONTES) $(LDLIBS)

debug: $(FONTES) src/vinculo.h
	$(CC) -std=c11 -O0 -g -Wall -Wextra -Wno-unused-parameter -o $(ALVO)-debug $(FONTES) $(LDLIBS)

testar: $(ALVO)
	./$(ALVO) testar testes

limpar:
	rm -f $(ALVO) $(ALVO)-debug

.PHONY: debug testar limpar
