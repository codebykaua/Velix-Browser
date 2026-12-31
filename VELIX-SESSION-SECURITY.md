# Proteção de sessão no Velix 0.5 RC3

## Como usar

No Windows, configure o Windows Hello em Configurações > Contas > Opções de entrada.
No Velix, abra Configurações > Privacidade e segurança > Proteção da sessão e ative
Exigir Windows Hello ao iniciar. Feche todas as janelas do Velix e abra de novo.
O Windows solicita a verificação. Se ela falhar ou for cancelada, o navegador fecha.
A opção vem desligada. Os sites continuam usando o perfil normal e seus cookies.

Se o Windows Hello deixar de funcionar, feche o navegador e altere
`lockOnStart` para `false` no config.json do perfil do Velix, ou restaure o
Windows Hello nas opções de entrada. O caminho é o diretório de configuração
retornado por ProjectDirs para Velix Browser.

## Escopo da revisão

* O armazenamento de cookies e sessões dos sites continua sob o WebView2.
  O gerenciador de senhas existente mantém seu armazenamento e proteção local.
* A ponte de downloads obtém cookies para a URL solicitada e só os envia à
  mesma origem. O código existente já tinha teste para esse limite.
* A formatação de diagnóstico das requisições de download omite URL, cookies e
  referenciador. Valores de cookies com caracteres de controle ou separadores
  inválidos são descartados na ponte.
* O bloqueio ocorre ao iniciar o processo, antes de abrir o perfil do navegador.
  Não há varredura contínua de CPU ou GPU. Janelas abertas permanecem acessíveis.
* A opção é uma barreira local de conveniência. Um programa malicioso executado
  na conta do Windows pode alterar a configuração, acessar dados ou usar uma
  sessão já aberta. Ela não impede o roubo de cookies por malware e não cifra
  o perfil com uma chave derivada do Windows Hello.
* Esta revisão foi limitada aos caminhos indicados. Não substitui auditoria
  independente do navegador, das dependências e do WebView2.

## Distribuição

O instalador inclui licença MIT, avisos de terceiros e o carregador WebView2.
Se o WebView2 Runtime estiver ausente, oferece instalar o componente da Microsoft
pela internet após verificar a assinatura no Windows. O instalador do Velix ainda
não tem assinatura Authenticode própria. A atualização automática do Velix permanece
desativada nesta versão. O WebView2 Evergreen recebe atualizações separadamente.

A compilação para Windows x64 e a extração do instalador foram verificadas em Linux.
Instalação, desinstalação e Windows Hello ainda precisam de teste em um Windows real.


## Consumo em segundo plano

No Windows, o Velix mantém a WebView e o documento da aba existentes ao trocar
de aba. Em segundo plano, solicita ao WebView2 uso menor de memória. Após o
tempo configurado em Configurações > Desempenho e memória, tenta suspender
a execução da página inativa. Ao voltar, solicita a retomada da mesma página.
O motor pode recusar a suspensão. Não há garantia de redução de CPU ou memória.

Meet, WhatsApp e Zoom ficam fora da suspensão automática. Abas com áudio,
carregamento ou conteúdo em edição também são preservadas quando detectados.
A detecção de respostas em andamento de ChatGPT e Claude depende da estrutura
dos sites e pode falhar. Suspender JavaScript pode interromper atividades em
segundo plano, inclusive sincronização. Não há fechamento automático da aba
por esse mecanismo. A restauração de uma sessão após fechar o navegador pode
carregar páginas novamente.

Não há varredura contínua de CPU ou GPU. O desempenho real e a retomada das
páginas ainda precisam ser medidos no Windows. Em outras plataformas, o
controle de suspensão do WebView2 não está disponível.
