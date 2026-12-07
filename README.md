# OxidStore plugin: Abandoned Carts

Plugin `integration` para o [OxidStore](https://github.com/oxid-store/oxid-store) que acha carrinhos
parados, guarda uma fila de recuperação e deixa um CRM puxar essa fila. Escrito em Rust com o Extism PDK.

Usa três capacidades que o lojista aprova ao instalar: `storage` (a fila fica no armazenamento do
plugin), `read: carts` (leitura de carrinhos, só de clientes que aceitaram marketing) e
`admin_panels` (a aba "Cart recovery" na tela do cliente).

**Requisito:** OxidStore com as capacidades de plugin da Fase 10 (`storage`, `read` e `admin_panels`).

## Build

Precisa só do Docker:

```bash
./build.sh
```

## Instalação

1. Abra o Admin em `/admin/plugins` e envie `dist/abandoned-carts.oxid`.
2. Defina o segredo do webhook (e, se quiser, os minutos de espera) e ative o plugin.
3. Teste:

```bash
curl -X POST http://localhost:5150/api/v1/webhooks/plugins/abandoned-carts \
  -H "x-abandoned-secret: <segredo>" -d '{"op":"scan"}'
curl -X POST http://localhost:5150/api/v1/webhooks/plugins/abandoned-carts \
  -H "x-abandoned-secret: <segredo>" -d '{"op":"export"}'
```

Detalhes da fila e do webhook em [AGENTS.md](AGENTS.md), que também vai dentro do pacote `.oxid`.

## Privacidade

**Atenção:** "aceitou marketing" aqui é a escolha de cookies do navegador, ligada à conta do cliente. Isso **não** é permissão para contatá-lo. Quem usa a fila para enviar mensagens precisa de base legal própria. A opção de marketing na conta do cliente está no roadmap do núcleo.

Os dados da fila ficam só neste plugin. Saem quando o cliente compra, esvazia o carrinho, retira o
consentimento de marketing ou é apagado da loja.
