# Abandoned Carts: integration notes

Plugin OxidStore do tipo `integration`. Mantém uma fila de carrinhos abandonados e a expõe por webhook.

## Como a fila funciona

- A cada 30 minutos o plugin lê os carrinhos parados há `idle_minutes` (padrão 60). Só entram clientes
  cuja última escolha de cookies aceitou marketing.
- Cada cliente tem uma entrada. Se o carrinho mudar, o status volta para `new`.
- A entrada sai da fila quando o cliente compra, esvazia o carrinho, retira o consentimento ou é
  apagado da loja (evento `customer.deleted`).

## Aviso

A fila usa a escolha de cookies ligada à conta, que não equivale a permissão para contato. Quem envia mensagens precisa de base legal própria.

## Webhook

`POST /api/v1/webhooks/plugins/abandoned-carts` com o cabeçalho `x-abandoned-secret`. Sem ele, `401`.

| Corpo | Efeito |
| :--- | :--- |
| `{"op":"scan"}` | Atualiza a fila agora e devolve `{"scanned": N}` |
| `{"op":"export"}` | Devolve `{"carts": [...]}` com status `new`. Com `"include_exported": true`, todos |
| `{"op":"mark_exported","customer_ids":["..."]}` | Marca como `exported` (até 200 por chamada) |

Cada carrinho traz `cart_id`, `customer` (`id`, `name`, `email`), `currency`, `subtotal_cents`,
`items`, `last_activity_at`, `first_seen_at` e `status`.

## Painel

Na tela do cliente, a aba "Cart recovery" mostra o status, desde quando está na fila e os itens.
