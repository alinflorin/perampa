# perampa

An MCP server that helps car repair shop owners (Romania first) manage customers, cars and repair quotes (*devize*) from the AI assistant they already use: the Claude mobile app or website, ChatGPT or Gemini, through a custom connector.

## Features

- Multi-tenant: a user can own or join several *services* (repair shops). The first one is the default.
- Customers (individuals or companies, with Romanian legal fields) and their cars (VIN and plate).
- Quotes with parts and labour, units of measure, discounts per line and in total, VAT (on by default, configurable), automatic numbering (default prefix `DEV`), editable at any time.
- Quote PDFs generated on the fly. Download links last 15 minutes; shareable customer links last 30 days and show a frozen snapshot.
- Optional line item catalog, per service.
- Service settings: legal data, contact data, terms and conditions, stamp image, logo, currency (RON by default), PDF language (Romanian or English).
- A simple landing page (Romanian and English, light, dark and automatic themes) with the connector URL, short setup steps for Gemini, ChatGPT, Claude and Muse, a ready-made prompt for agents that can install their own connector, a link to `/llms.txt`, footer links to Terms of Service and Privacy Policy pages, and a suggested line for the user's agent instructions so it uses perampa for everything about their repair shop.

## Domain details

- **Services:** one or more per user; the creator is the owner and the only one who can delete it. Other members have the same rights otherwise and are added by email.
- **Customers:** individuals (optional CNP) or companies (company name, CUI, registration number, address), with contact data; each can have several cars (VIN, plate, make, model, year). Deleting is soft: data stays.
- **Quotes:** customer, car, odometer at issue time, parts and labour lines with units (pieces, hours, litres, grams, ...), discounts per line and total, prices stored without VAT, no statuses. No invoices: use another tool such as SmartBill.
- **Lists** (users, customers, cars, quotes, catalog) support filtering, sorting, search and pagination.

## License

MIT, see [LICENSE](LICENSE).

## Roadmap

- Parts catalogs lookup.
- Service procedures lookup.

> The first version is implemented but has not been run end to end yet: the maintainer's first local run on the development cluster is the first real integration test. Technical documentation for developers and agents lives in [AGENTS.md](AGENTS.md).
