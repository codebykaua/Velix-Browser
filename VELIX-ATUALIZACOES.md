# Atualizações do Velix 1.0

O Velix consulta as releases públicas de https://github.com/codebykaua/Velix-Browser .
As verificações e a instalação automática vêm ativadas. Em Configurações > Sobre,
é possível desativar cada opção. O canal estável ignora pré-lançamentos.

A atualização baixada é conferida com SHA256SUMS.txt da mesma release, fica
preparada para a próxima abertura e pode ser aplicada antes pelo comando de
reinício. O navegador não reinicia sozinho durante a sessão. O instalador
preserva o perfil do usuário. Instalações para todos os usuários podem pedir
permissão de administrador.

## Publicação

1. Atualize a versão em Cargo.toml e Cargo.lock.
2. Em Windows com Rust e NSIS, execute
   `./packaging/windows/build-velix.ps1 -Makensis 'C:\\Program Files (x86)\\NSIS\\makensis.exe'`.
3. Publique na mesma GitHub Release o instalador
   `velix-v<VERSAO>-windows-x64-setup.exe` e `SHA256SUMS.txt`.
   A tag deve ser `v<VERSAO>`, por exemplo v1.0.1. Os nomes e hashes devem corresponder.
4. Como alternativa, o workflow Windows cria e publica os arquivos quando
   uma tag correspondente é enviada. A execução manual gera um artefato.

O SHA-256 detecta divergências do arquivo publicado. A confiança depende do HTTPS
e do controle do repositório GitHub. O manifesto e o instalador ainda não têm
assinatura criptográfica independente. Proteja a conta GitHub com autenticação
de dois fatores e restrinja quem pode publicar. Assinatura de releases com
chave independente e assinatura Authenticode são melhorias futuras.

A licença MIT e os créditos do Gunwale permanecem em LICENSE e
THIRD-PARTY-NOTICES.md. O instalador foi compilado para Windows x64.
