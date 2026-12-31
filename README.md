# Velix Browser

Navegador desktop para Windows baseado no [Gunwale](https://github.com/Hansolox80/gunwale), com adaptações do Velix.

## Versão 1.0.1

O menu de contexto oferece **Traduzir página com Google** em páginas públicas.
A opção abre uma nova aba com o serviço do Google. O endereço enviado não inclui
credenciais, parâmetros de consulta ou fragmentos. Páginas privadas, locais e
que exigem login podem não ser traduzidas. A opção fica indisponível em janelas privadas.

## Compilar

Instale Rust e NSIS no Windows e execute
`./packaging/windows/build-velix.ps1 -Makensis 'C:\Program Files (x86)\NSIS\makensis.exe'`.
Os arquivos de instalação e SHA256SUMS.txt ficam em `dist/`.

## Licença e créditos

Consulte [LICENSE](LICENSE), [CREDITS.md](CREDITS.md) e
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). A documentação original está em
[docs/GUNWALE-README.md](docs/GUNWALE-README.md).

Veja [VELIX-ATUALIZACOES.md](VELIX-ATUALIZACOES.md) para publicar atualizações.
