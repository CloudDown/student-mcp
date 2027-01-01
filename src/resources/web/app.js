const $=id=>document.getElementById(id),storage={get(key,fallback=null){try{return localStorage.getItem(key)??fallback}catch{return fallback}},set(key,value){try{localStorage.setItem(key,value)}catch{}}};let key=location.hash.slice(1)||sessionStorage.getItem('admin');if(key)sessionStorage.setItem('admin',key);history.replaceState(null,'',location.pathname);
const languages=['fr','es','en'];
let language='en';
let languageVersion=0,languageLoaded=false,languageSave=Promise.resolve();
const MAX_PERSONAL_INSTRUCTIONS=2000;
const personalInstructions={saved:'',draft:'',version:0,busy:false,status:'',error:false};
// Theme is a local display preference: light by default, dark when chosen.
let theme=storage.get('student-mcp.theme')==='dark'?'dark':'light';
if(document.documentElement){document.documentElement.dataset=document.documentElement.dataset||{};document.documentElement.dataset.theme=theme;}
const savedLanguage=storage.get('student-mcp.language');language=languages.includes(savedLanguage)?savedLanguage:(navigator.language||'en').split('-')[0];
if(!languages.includes(language))language='en';
// English is the source language; only UI copy is translated, never account data or server diagnostics.
const translations={
 'Web':['Web','Web'], 'On this computer':['Sur cet ordinateur','En este ordenador'],
 'Choose an assistant app':['Choisis une application assistante','Elige una aplicación asistente'],
 'Detected apps':['Applications détectées','Aplicaciones detectadas'], 'Not detected apps':['Applications non détectées','Aplicaciones no detectadas'],
 'Scan again':['Relancer le scan','Volver a buscar'], 'Scanning…':['Recherche…','Buscando…'],
 'Detected':['Détectée','Detectada'], 'Not detected':['Non détectée','No detectada'],
 'Settings saved':['Réglages enregistrés','Ajustes guardados'],
 'Remove setup':['Retirer la configuration','Quitar la configuración'], 'Removing…':['Retrait…','Quitando…'],
 'Remove student-mcp from this app? Your other MCP servers stay unchanged and a backup is created.':['Retirer student-mcp de cette application ? Tes autres serveurs MCP restent inchangés et une sauvegarde est créée.','¿Quitar student-mcp de esta aplicación? Tus otros servidores MCP no cambian y se crea una copia de seguridad.'],
    'Other apps':['Autres applications','Otras aplicaciones'],
 'Reload MCP in the app to use the saved settings.':['Recharge les MCP dans l’application pour utiliser ces réglages.','Recarga los MCP en la aplicación para usar estos ajustes.'],
 'Settings apply automatically in OpenCode.':['Les réglages s’appliquent automatiquement dans OpenCode.','Los ajustes se aplican automáticamente en OpenCode.'],
 'Sign in':['Se connecter','Iniciar sesión'],
 'Moodle browser sign-in did not finish. Check that your school allows the Moodle mobile app, or choose Manual sign-in to try your password.':['La connexion Moodle n’a pas abouti. Vérifie que ton établissement autorise l’application mobile Moodle, ou choisis la connexion manuelle avec ton mot de passe.','El inicio de sesión de Moodle no finalizó. Comprueba que tu institución permite la aplicación móvil de Moodle o elige el inicio de sesión manual con tu contraseña.'],
 'This Moodle does not offer browser sign-in. Sign in with your username and password instead.':['Ce Moodle n’autorise pas la connexion par navigateur. Connecte-toi avec ton identifiant et ton mot de passe.','Este Moodle no permite el inicio de sesión con el navegador. Inicia sesión con tu usuario y contraseña.'],
 'Manual sign-in':['Connexion manuelle','Inicio de sesión manual'],
 'Rename account':['Renommer le compte','Cambiar el nombre de la cuenta'],
 'Account name':['Nom du compte','Nombre de la cuenta'],
 'e.g. Léa':['Ex. : Léa','P. ej., Léa'],
 'Save':['Enregistrer','Guardar'],
 'Account name saved':['Nom du compte enregistré','Nombre de la cuenta guardado'],
 'Use an account name of at most 80 characters, without control characters.':['Utilise un nom de compte de 80 caractères maximum, sans caractères de contrôle.','Usa un nombre de cuenta de hasta 80 caracteres, sin caracteres de control.'],
 'Session cookie or access token':['Cookie de session ou jeton d’accès','Cookie de sesión o token de acceso'],
 'Sign in on your school’s website. A private browser profile remembers this account; MFA may be requested again.':['Connecte-toi sur le site de ton établissement. Un profil de navigateur privé conserve ce compte ; le MFA peut être redemandé.','Inicia sesión en el sitio de tu institución. Un perfil privado del navegador conserva esta cuenta; se puede volver a solicitar MFA.'],
 'Finish signing in; this page will update automatically.':['Termine la connexion ; cette page se mettra à jour automatiquement.','Termina de iniciar sesión; esta página se actualizará automáticamente.'],
 'Preparing the sign-in browser…':['Préparation du navigateur de connexion…','Preparando el navegador de inicio de sesión…'],
  'Opening the sign-in window…':['Ouverture de la fenêtre de connexion…','Abriendo la ventana de inicio de sesión…'],
 'Student MCP':['MCP étudiant','MCP estudiante'],
 'Change language':['Changer de langue','Cambiar idioma'], 'Language':['Langue','Idioma'], 'Preferences':['Préférences','Preferencias'], 'Appearance':['Apparence','Apariencia'], 'Light':['Clair','Claro'], 'Dark':['Sombre','Oscuro'], 'Dark mode':['Mode sombre','Modo oscuro'], 'Back to settings':['Retour aux réglages','Volver a ajustes'], 'Activate dark mode':['Activer le mode sombre','Activar el modo oscuro'], 'Activate light mode':['Activer le mode clair','Activar el modo claro'],
 'Personal instructions':['Consignes personnelles','Instrucciones personales'],
 'Back':['Retour','Volver'],
 'For your assistants':['Pour tes assistants','Para tus asistentes'],
 'Instructions saved':['Enregistrées','Guardadas'],
 'Unsaved draft':['Brouillon non enregistré','Borrador sin guardar'],
 'Example: Keep answers short and cite the page for each source.':['Exemple : Réponds en quelques lignes et cite la page de chaque source.','Ejemplo: Responde en pocas líneas y cita la página de cada fuente.'],
 'Saved':['Enregistré','Guardado'], 'Saving…':['Enregistrement…','Guardando…'],
 'Personal instructions must be at most 2000 characters.':['Les consignes personnelles doivent contenir au maximum 2 000 caractères.','Las instrucciones personales deben tener como máximo 2000 caracteres.'],
 'Personal instructions cannot contain control characters other than line breaks and tabs.':['Les consignes personnelles ne peuvent pas contenir de caractères de contrôle autres que les retours à la ligne et les tabulations.','Las instrucciones personales no pueden contener caracteres de control distintos de los saltos de línea y las tabulaciones.'],
 'Provide personal instructions as text.':['Fournis les consignes personnelles sous forme de texte.','Proporciona las instrucciones personales como texto.'],
 'Help and feedback':['Aide et retours','Ayuda y comentarios'], 'Help':['Aide','Ayuda'], 'Report a problem':['Signaler un problème','Informar de un problema'],
 'Install update':['Installer la mise à jour','Instalar actualización'],
 'Checking for updates…':['Vérification des mises à jour…','Buscando actualizaciones…'],
 'Up to date':['À jour','Actualizado'],
 'Update check failed':['Vérification impossible','No se pudo comprobar'],
 'No network connection':['Aucune connexion réseau','Sin conexión de red'],
 'Update failed':['Mise à jour impossible','No se pudo actualizar'],
 'No update available':['Aucune mise à jour disponible','No hay actualización disponible'],
 'Update already in progress':['Mise à jour déjà en cours','Actualización ya en curso'],
 'Downloading update…':['Téléchargement de la mise à jour…','Descargando actualización…'],
 'Update ready. student-mcp will restart or open its installer.':['Mise à jour prête. student-mcp va redémarrer ou ouvrir son installateur.','Actualización lista. student-mcp se reiniciará o abrirá su instalador.'],
 ', selected':[', sélectionné',', seleccionada'],
 'MCP tools':['Outils MCP','Herramientas MCP'],
 'Loading tools…':['Chargement des outils…','Cargando herramientas…'],
 'Could not load tools.':['Impossible de charger les outils.','No se pudieron cargar las herramientas.'],
 'No tools available.':['Aucun outil disponible.','No hay herramientas disponibles.'],
 'Tour with Milo':['Visite avec Milo','Visita con Milo'], 'Guided tour':['Visite guidée','Visita guiada'], 'Next':['Suivant','Siguiente'], 'Done':['Terminé','Listo'],
 'What’s new':['Quoi de neuf','Novedades'], 'View what’s new':['Voir les nouveautés','Ver las novedades'], 'Upcoming':['À venir','Próximamente'], 'Loading…':['Chargement…','Cargando…'], 'Could not load the latest changes.':['Impossible de charger les nouveautés.','No se pudieron cargar las novedades.'],
 'Your link':['Ton lien','Tu enlace'], 'Confirm removal':['Confirmer le retrait','Confirmar retirada'], 'Your links':['Tes liens','Tus enlaces'], 'View tools':['Voir les outils','Ver herramientas'], 'Welcome!':['Bienvenue !','¡Bienvenido!'], 'Pick your school':['Choisis ton établissement','Elige tu institución'],
 'Your account':['Ton compte','Tu cuenta'],
 'Assistant access':['Accès des assistants','Acceso de los asistentes'],
 'Connection not checked. Open the service again in a moment.':['Connexion non vérifiée. Rouvre le service dans un instant.','Conexión sin comprobar. Vuelve a abrir el servicio en un momento.'],
 'Actions for':['Actions pour','Acciones para'],
 'Confirm disconnection':['Confirmer la déconnexion','Confirmar desconexión'],
 'Choose your assistant':['Choisis ton assistant','Elige tu asistente'],
 'Remove setup':['Retirer la configuration','Quitar la configuración'],
 'What are tools?':['À quoi servent les outils ?','¿Para qué sirven las herramientas?'],
 'Security code':['Code de sécurité','Código de seguridad'],
 'Still not received?':['Toujours pas reçu ?','¿Aún no lo has recibido?'],
 'Launch at startup':['Lancer au démarrage','Iniciar al arrancar'],
 'Search your school':['Recherche ton établissement','Busca tu institución'],
 'Copy':['Copier','Copiar'],
 'Your assistant':['Ton assistant','Tu asistente'],
 'Set up Claude':['Configurer Claude','Configurar Claude'], 'Set up ChatGPT':['Configurer ChatGPT','Configurar ChatGPT'], 'Set up Gemini':['Configurer Gemini','Configurar Gemini'],
 'Set up your assistant':['Configurer ton assistant','Configurar tu asistente'], 'Choose a local app or the web.':['Choisis une application locale ou le web.','Elige una aplicación local o la web.'],
 'Checking local setup…':['Vérification de la configuration locale…','Comprobando la configuración local…'],
 'Restart the assistant to finish setup.':['Redémarre l’assistant pour terminer la configuration.','Reinicia el asistente para terminar la configuración.'],
 'This updates the assistant’s MCP settings. Your other servers stay unchanged and a backup is created.':['Cette action modifie les réglages MCP de l’assistant. Tes autres serveurs restent inchangés et une sauvegarde est créée.','Esto actualiza los ajustes MCP del asistente. Tus otros servidores no cambian y se crea una copia de seguridad.'],
 'Confirm setup':['Confirmer la configuration','Confirmar configuración'], 'Configured':['Configuré','Configurado'],
 'No supported local app was found.':['Aucune application locale compatible n’a été détectée.','No se encontró una aplicación local compatible.'],
 'Gemini CLI not detected':['Gemini CLI non détecté','Gemini CLI no detectado'],
 'Claude Desktop not detected':['Claude Desktop non détecté','Claude Desktop no detectado'],
 'Open Claude Desktop once, then return here, or use the web guide.':['Ouvre Claude Desktop une fois, puis reviens ici, ou utilise le guide web.','Abre Claude Desktop una vez y vuelve aquí, o usa la guía web.'],
 'Install Gemini CLI or use the Gemini web guide.':['Installe Gemini CLI ou utilise le guide web de Gemini.','Instala Gemini CLI o usa la guía web de Gemini.'],
 'ChatGPT connects to remote MCP servers. Your public HTTPS link is required.':['ChatGPT se connecte à des serveurs MCP distants. Ton lien HTTPS public est nécessaire.','ChatGPT se conecta a servidores MCP remotos. Se necesita tu enlace HTTPS público.'],
 'Your public link':['Ton lien public','Tu enlace público'], 'Enable your public link':['Activer ton lien public','Activar tu enlace público'],
 'Your public link is not ready. Open link settings and turn on From the web.':['Ton lien public n’est pas prêt. Ouvre les réglages du lien et active Depuis le web.','Tu enlace público no está listo. Abre los ajustes del enlace y activa Desde la web.'],
 'Open link settings':['Ouvrir les réglages du lien','Abrir ajustes del enlace'], 'Open official settings':['Ouvrir les réglages officiels','Abrir ajustes oficiales'], 'Official guide':['Guide officiel','Guía oficial'],
 'Prepare your link':['Préparer ton lien','Prepara tu enlace'], 'Copy the complete public HTTPS link. Keep it private.':['Copie le lien HTTPS public complet. Garde-le privé.','Copia el enlace HTTPS público completo. Manténlo privado.'],
 'Open Claude connectors':['Ouvrir les connecteurs Claude','Abrir conectores de Claude'], 'Go to Customize > Connectors, select + Add, then Add custom connector.':['Va dans Personnaliser > Connecteurs, choisis + Ajouter, puis Ajouter un connecteur personnalisé.','Ve a Personalizar > Conectores, selecciona + Añadir y luego Añadir conector personalizado.'],
 'Add the MCP server':['Ajouter le serveur MCP','Añadir el servidor MCP'], 'Name it student-mcp and paste your public link. Choose No sign in if Claude asks for authentication.':['Nomme-le student-mcp et colle ton lien public. Choisis Aucune connexion si Claude demande une authentification.','Llámalo student-mcp y pega tu enlace público. Elige Sin inicio de sesión si Claude pide autenticación.'],
 'Enable student-mcp in a chat':['Activer student-mcp dans une conversation','Activar student-mcp en un chat'], 'Use + > Connectors in a conversation and enable student-mcp.':['Utilise + > Connecteurs dans une conversation et active student-mcp.','Usa + > Conectores en una conversación y activa student-mcp.'],
 'Open ChatGPT Plugins':['Ouvrir les plugins ChatGPT','Abrir plugins de ChatGPT'], 'Select +, then Add custom MCP server.':['Choisis +, puis Ajouter un serveur MCP personnalisé.','Selecciona + y luego Añadir servidor MCP personalizado.'],
 'Enter student-mcp as the name and paste the complete HTTPS URL under Connection. Select no authentication when offered.':['Saisis student-mcp comme nom et colle l’URL HTTPS complète dans Connexion. Choisis aucune authentification si l’option est proposée.','Escribe student-mcp como nombre y pega la URL HTTPS completa en Conexión. Selecciona sin autenticación cuando se ofrezca.'],
 'Review and create':['Vérifier et créer','Revisar y crear'], 'Review the risk notice, create the plugin, then check the discovered tools. Availability depends on your plan and workspace permissions.':['Lis l’avertissement, crée le plugin, puis vérifie les outils détectés. La disponibilité dépend de ton forfait et des permissions de l’espace de travail.','Revisa el aviso, crea el plugin y comprueba las herramientas detectadas. La disponibilidad depende de tu plan y de los permisos del espacio de trabajo.'],
 'Use the plugin in a chat':['Utiliser le plugin dans une conversation','Usar el plugin en un chat'], 'Start a chat, type @ and select student-mcp.':['Commence une conversation, saisis @ et choisis student-mcp.','Empieza un chat, escribe @ y selecciona student-mcp.'],
 'Paste your public HTTPS MCP URL and select Next. If credentials are requested, review the official authentication instructions.':['Colle ton URL MCP HTTPS publique et choisis Suivant. Si des identifiants sont demandés, suis les instructions officielles d’authentification.','Pega tu URL MCP HTTPS pública y selecciona Siguiente. Si se piden credenciales, sigue las instrucciones oficiales de autenticación.'],
 'Confirm and test':['Confirmer et tester','Confirmar y probar'], 'Follow the security prompts, then use @student-mcp in Gemini. Custom apps currently require an eligible personal Google Account and may be limited by region and language.':['Suis les consignes de sécurité, puis utilise @student-mcp dans Gemini. Les applications personnalisées exigent un compte Google personnel admissible et peuvent être limitées selon la région et la langue.','Sigue los avisos de seguridad y usa @student-mcp en Gemini. Las aplicaciones personalizadas requieren una cuenta personal de Google compatible y pueden variar según la región y el idioma.'],
 'Verify the local connection':['Vérifier la connexion locale','Verificar la conexión local'], 'Restart Claude Desktop, then open + > Connectors to see student-mcp and its tools.':['Redémarre Claude Desktop, puis ouvre + > Connecteurs pour voir student-mcp et ses outils.','Reinicia Claude Desktop y abre + > Conectores para ver student-mcp y sus herramientas.'],
 'Official Claude connector steps':['Étapes officielles des connecteurs Claude','Pasos oficiales de los conectores de Claude'], 'Official ChatGPT plugin steps':['Étapes officielles des plugins ChatGPT','Pasos oficiales de los plugins de ChatGPT'], 'Official Gemini custom app steps':['Étapes officielles des applications Gemini','Pasos oficiales de las aplicaciones de Gemini'],
 'On this computer':['Sur cet ordinateur','En este ordenador'], 'From the web':['Depuis le web','Desde la web'],
 'Active':['Actif','Activo'], 'Off':['Désactivé','Desactivado'], 'Unavailable':['Indisponible','No disponible'],
 'Available to assistants':['Disponible pour les assistants','Disponible para los asistentes'],
 'Click again to disconnect this account.':['Clique encore pour déconnecter ce compte.','Haz clic otra vez para desconectar esta cuenta.'],
 'Creating your public link…':['Création de ton lien public…','Creando tu enlace público…'],
 'Reconnecting your public link…':['Reconnexion de ton lien public…','Reconectando tu enlace público…'],
 'Public link unavailable — click to retry':['Lien public indisponible — réessayer','Enlace público no disponible — reintentar'],
 'Public link off — click to enable':['Lien public désactivé — activer','Enlace público desactivado — activar'],
 'Connect a service to create your link':['Connecte un service pour créer ton lien','Conecta un servicio para crear tu enlace'],
 'Copy link':['Copier le lien','Copiar enlace'], 'Back to services':['Retour aux services','Volver a los servicios'],
 'Back to Moodle':['Retour à Moodle','Volver a Moodle'], 'Back to Omnivox':['Retour à Omnivox','Volver a Omnivox'], 'Back to Brightspace':['Retour à Brightspace','Volver a Brightspace'], 'Back to Canvas':['Retour à Canvas','Volver a Canvas'],
 'Accounts':['Comptes','Cuentas'], 'Add account':['Ajouter un compte','Añadir cuenta'],
 'DevTools → Application/Storage → Cookies':['Outils de développement → Application/Stockage → Cookies','Herramientas de desarrollo → Aplicación/Almacenamiento → Cookies'],
 'Username':['Nom d’utilisateur','Nombre de usuario'], 'firstname.lastname':['prenom.nom','nombre.apellido'],
 'Password':['Mot de passe','Contraseña'], 'Moodle password':['Mot de passe Moodle','Contraseña de Moodle'],
 'Omnivox address':['Adresse Omnivox','Dirección de Omnivox'], 'Student number':['Numéro étudiant','Número de estudiante'],
 'Omnivox password':['Mot de passe Omnivox','Contraseña de Omnivox'], 'Site address':['Adresse du site','Dirección del sitio'],
 'Cookie value':['Valeur du cookie','Valor de la cookie'],
 'Connecting…':['Connexion…','Conectando…'], 'Save changes':['Enregistrer','Guardar cambios'],
 'Connection failed':['Échec de la connexion','Error de conexión'], 'Checking connection…':['Vérification de la connexion…','Comprobando la conexión…'],
 'Connected':['Connecté','Conectado'], 'Retry':['Réessayer','Reintentar'], 'Edit sign-in':['Modifier les identifiants','Cambiar credenciales'],
 'Disconnect':['Déconnecter','Desconectar'], 'Identity verification':['Vérification d’identité','Verificación de identidad'],
 'Security code (6 digits)':['Code de sécurité (6 chiffres)','Código de seguridad (6 dígitos)'],
 'Verifying…':['Vérification…','Verificando…'], 'Verify and connect':['Vérifier et connecter','Verificar y conectar'],
 'Send a new code':['Envoyer un nouveau code','Enviar un nuevo código'], 'Cancel verification':['Annuler la vérification','Cancelar verificación'],
 'Public link is off. Turn the switch on to restore your stable HTTPS link through student-mcp.win. No account needed.':['Le lien public est désactivé. Active-le pour rétablir ton lien HTTPS stable via student-mcp.win. Aucun compte requis.','El enlace público está desactivado. Actívalo para restablecer tu enlace HTTPS estable mediante student-mcp.win. No necesitas una cuenta.'],
 'Opening your stable HTTPS link through student-mcp.win.':['Ouverture de ton lien HTTPS stable via student-mcp.win.','Abriendo tu enlace HTTPS estable mediante student-mcp.win.'],
 'Reconnecting to student-mcp.win. Your saved link stays the same.':['Reconnexion à student-mcp.win. Ton lien enregistré reste identique.','Reconectando a student-mcp.win. Tu enlace guardado sigue siendo el mismo.'],
 'The public link was not created. Turn the switch on to try again.':['Le lien public n’a pas été créé. Active-le pour réessayer.','No se ha creado el enlace público. Actívalo para volver a intentarlo.'],
 'No service is connected yet. Turn the switch on to create the HTTPS link anyway.':['Aucun service n’est encore connecté. Active-le pour créer quand même le lien HTTPS.','Todavía no hay servicios conectados. Activa el enlace para crear el enlace HTTPS de todos modos.'],
 'Copied':['Copié','Copiado'], 'Request failed':['Échec de la requête','Error en la solicitud'],
 'Disconnected':['Déconnecté','Desconectado'], 'Code sent':['Code envoyé','Código enviado'], 'Cancelled':['Annulé','Cancelado'],
 'student-mcp stopped':['student-mcp arrêté','student-mcp detenido'],
 'No pending verification':['Aucune vérification en cours','No hay ninguna verificación pendiente'],
 'Omnivox is not connected anymore.':['Omnivox n’est plus connecté.','Omnivox ya no está conectado.'],
 'Brightspace is not connected anymore.':['Brightspace n’est plus connecté.','Brightspace ya no está conectado.'],
 'Moodle is not connected anymore.':['Moodle n’est plus connecté.','Moodle ya no está conectado.'],
 'Canvas is not connected anymore.':['Canvas n’est plus connecté.','Canvas ya no está conectado.'],
 'The Omnivox verification session expired. Sign in again.':['La session de vérification Omnivox a expiré. Reconnecte-toi.','La sesión de verificación de Omnivox ha caducado. Vuelve a iniciar sesión.'],
 'Connect this service before changing its enabled state.':['Connecte ce service avant de modifier l’accès.','Conecta este servicio antes de cambiar el acceso.'],
 'A connection operation is in progress. Wait for it to finish.':['Une connexion est en cours. Attends qu’elle se termine.','Hay una conexión en curso. Espera a que termine.'],
 'Enter the 6-digit security code sent to your Omnivox Mobile app.':['Saisis le code de sécurité à 6 chiffres envoyé à l’application Omnivox Mobile.','Introduce el código de seguridad de 6 dígitos enviado a la aplicación Omnivox Mobile.'],
 'Enter the 6-digit code from your authenticator or security token.':['Saisis le code à 6 chiffres de ton application d’authentification ou de ton jeton de sécurité.','Introduce el código de 6 dígitos de tu aplicación de autenticación o token de seguridad.'],
 'Enter the 6-digit security code provided by your school.':['Saisis le code de sécurité à 6 chiffres fourni par ton établissement.','Introduce el código de seguridad de 6 dígitos proporcionado por tu institución.'],
 'Enter the 6-digit security code from Omnivox.':['Saisis le code de sécurité Omnivox à 6 chiffres.','Introduce el código de seguridad de Omnivox de 6 dígitos.'],
 'Omnivox blocked further code attempts. Wait a few minutes, then sign in again.':['Omnivox a bloqué les nouvelles tentatives. Attends quelques minutes, puis reconnecte-toi.','Omnivox bloqueó nuevos intentos. Espera unos minutos y vuelve a iniciar sesión.'],
 'The security code is invalid or has expired. Try the latest code or request a new one.':['Le code de sécurité est invalide ou expiré. Essaie le plus récent ou demandes-en un nouveau.','El código de seguridad no es válido o ha caducado. Prueba el más reciente o solicita uno nuevo.'],
 'A new code cannot be requested for this verification session.':['Impossible de demander un nouveau code pour cette session de vérification.','No se puede solicitar un nuevo código para esta sesión de verificación.'],
 'Omnivox has reached its code resend limit. Wait a few minutes before requesting another code.':['La limite de renvoi de codes Omnivox est atteinte. Attends quelques minutes avant de réessayer.','Se alcanzó el límite de reenvío de códigos de Omnivox. Espera unos minutos antes de intentarlo de nuevo.'],
 'Omnivox did not confirm sending a new code. Try again.':['Omnivox n’a pas confirmé l’envoi d’un nouveau code. Réessaie.','Omnivox no confirmó el envío de un nuevo código. Inténtalo de nuevo.'],
 'This Omnivox identity verification method is not supported by the app.':['Cette méthode de vérification Omnivox n’est pas prise en charge.','Esta aplicación no admite este método de verificación de Omnivox.'],
 'Could not copy the link. Open link settings and select the link to copy it manually.':['Impossible de copier le lien. Ouvre les réglages du lien et sélectionne le lien pour le copier manuellement.','No se pudo copiar el enlace. Abre los ajustes del enlace y selecciona el enlace para copiarlo manualmente.']
};
// Localized UI summaries keyed by stable MCP tool name. MCP names and schemas remain untouched.
// Keep a summary for every tool returned by /tools/{service}; the browser test checks coverage.
Object.assign(translations,{
 'Keep this link private.':['Garde ce lien privé.','Mantén este enlace privado.'],
 'Click path':['Boutons à suivre','Botones que seguir'],
 'Free: 1 custom connector.':['Free : 1 connecteur personnalisé.','Free: 1 conector personalizado.'],
 'Your custom app':['Ton application personnalisée','Tu aplicación personalizada'],
 'Use student-mcp: what are my deadlines this week?':['Avec student-mcp, quelles sont mes échéances cette semaine ?','Con student-mcp, ¿cuáles son mis fechas de entrega esta semana?'],
 'Paste the complete HTTPS link in the connector settings, not in a conversation. Keep student-mcp running.':['Colle le lien HTTPS complet dans les réglages du connecteur, pas dans une conversation. Garde student-mcp ouvert.','Pega el enlace HTTPS completo en los ajustes del conector, no en una conversación. Mantén student-mcp abierto.'],
 'Close':['Fermer','Cerrar'],
 'Cancel':['Annuler','Cancelar'],
 'Availability depends on your plan and workspace permissions.':['La disponibilité dépend de ton forfait et des permissions de ton espace de travail.','La disponibilidad depende de tu plan y de los permisos de tu espacio de trabajo.'],
 'Set up an assistant':['Configurer un assistant','Configurar un asistente'],
 'Your courses, one conversation away.':['Tes cours, directement dans ton assistant.','Tus cursos, directamente en tu asistente.'],
 'Set up Grok':['Configurer Grok','Configurar Grok'],
 'Gemini · Connectors → + Custom':['Gemini · Connecteurs → + Custom','Gemini · Conectores → + Custom'], 'Gemini · Connect to an MCP server':['Gemini · Se connecter à un serveur MCP','Gemini · Conectar a un servidor MCP'],
 'Leave the optional OAuth client ID and secret blank.':['Laisse vides les champs facultatifs client ID et secret OAuth.','Deja vacíos el ID de cliente y el secreto OAuth opcionales.'],
 'Accept the security and privacy risks':['Accepte les risques de sécurité et de confidentialité','Acepta los riesgos de seguridad y privacidad'], 'Connect':['Connecter','Conectar'],
 'Manage connectors':['Gérer les connecteurs','Administrar conectores'], 'Add a custom connector':['Ajouter un connecteur personnalisé','Añadir un conector personalizado'], 'Add MCP':['Ajouter MCP','Añadir MCP'], 'Add (or Continue)':['Ajouter (ou Continuer)','Añadir (o Continuar)'],
 'Grok · + → Connectors → Manage connectors':['Grok · + → Connecteurs → Gérer les connecteurs','Grok · + → Conectores → Administrar conectores'], 'Grok · Add MCP Server':['Grok · Ajouter un serveur MCP','Grok · Añadir servidor MCP'],
 'Open Grok settings':['Ouvrir Grok','Abrir Grok'],
 'Screenshot arrows':['Flèches de la capture','Flechas de la captura'],
 'Grok’s placeholder shows /sse. Keep your complete /mcp/ link unchanged. The connector was not submitted during capture.':['L’exemple de Grok affiche /sse. Garde ton lien /mcp/ complet sans le modifier. Le connecteur n’a pas été enregistré lors de la capture.','El ejemplo de Grok muestra /sse. Conserva tu enlace /mcp/ completo sin modificarlo. No se guardó el conector durante la captura.'],
 'Start a new conversation and ask Grok to use student-mcp.':['Ouvre une conversation et demande à Grok d’utiliser student-mcp.','Abre una conversación y pide a Grok que use student-mcp.'],
 'Connection method':['Mode de connexion','Método de conexión'],
 'Setup steps':['Étapes de connexion','Pasos de conexión'],
 'Open settings':['Ouvrir les réglages','Abrir ajustes'],
 'Add the server':['Ajouter le serveur','Añadir el servidor'],
 'Ask a question':['Poser une question','Hacer una pregunta'],
 'Settings':['Réglages','Ajustes'], 'Try it':['Essai','Probar'],
 'Check the app':['Vérifier l’application','Comprobar la aplicación'], 'Set up':['Configurer','Configurar'], 'Restart':['Redémarrer','Reiniciar'],
 'App':['Appli','App'], 'Setup':['Réglages','Ajustes'],
 'This link lets your assistants access the school accounts you have enabled.':['Ce lien permet à tes assistants d’accéder aux comptes scolaires que tu as activés.','Este enlace permite que tus asistentes accedan a las cuentas escolares que has activado.'],
 'Keep this link private. Paste it in the connector settings, never in a conversation.':['Garde ce lien privé. Colle-le dans les réglages du connecteur, jamais dans une conversation.','Mantén este enlace privado. Pégalo en los ajustes del conector, nunca en una conversación.'],
 'Keep student-mcp running and this computer awake while using your assistant.':['Garde student-mcp ouvert et cet ordinateur allumé pendant que tu utilises ton assistant.','Mantén student-mcp abierto y este ordenador encendido mientras usas tu asistente.'],
 'Your school':['Ton établissement','Tu institución'],
 'Your school connects through student-mcp to your assistant':['Ton établissement se connecte à ton assistant via student-mcp','Tu institución se conecta a tu asistente a través de student-mcp'],
 'Open the connector settings':['Ouvre les réglages MCP','Abre los ajustes MCP'],
 'Add a connection in your assistant, not in the chat.':['Ajoute une connexion dans ton assistant, pas dans la conversation.','Añade una conexión en tu asistente, no en el chat.'],
 'Open the settings in a new tab, then follow these clicks.':['Ouvre les réglages dans un nouvel onglet, puis suis ces étapes.','Abre los ajustes en otra pestaña y sigue estos pasos.'],
 'Open your assistant’s settings, then find MCP, Connectors or Integrations.':['Dans les réglages de ton assistant, cherche MCP, Connecteurs ou Intégrations.','En los ajustes de tu asistente, busca MCP, Conectores o Integraciones.'],
 'Choose Add server or Add custom connector. The exact labels depend on your app.':['Choisis Ajouter un serveur ou Ajouter un connecteur personnalisé. Le libellé dépend de ton application.','Elige Añadir servidor o Añadir conector personalizado. El nombre depende de tu aplicación.'],
 'Open Customize → Connectors.':['Ouvre Personnalisation → Connecteurs.','Abre Personalizar → Conectores.'],
 'Click + Add → Add custom connector.':['Clique sur + Ajouter → Ajouter un connecteur personnalisé.','Haz clic en + Añadir → Añadir conector personalizado.'],
 'Open ChatGPT Plugins.':['Ouvre les Plugins de ChatGPT.','Abre los Plugins de ChatGPT.'],
 'Click + → Add custom MCP server.':['Clique sur + → Add custom MCP server.','Haz clic en + → Add custom MCP server.'],
 'Click + Custom at the top right.':['Clique sur + Custom en haut à droite.','Haz clic en + Custom arriba a la derecha.'],
 'Open Claude settings':['Ouvrir Claude','Abrir Claude'], 'Open ChatGPT settings':['Ouvrir ChatGPT','Abrir ChatGPT'], 'Open Gemini settings':['Ouvrir Gemini','Abrir Gemini'],
 'Claude · Add custom connector':['Claude · Ajouter un connecteur personnalisé','Claude · Añadir conector personalizado'],
 'OpenAI · documented setup steps':['OpenAI · étapes du guide officiel','OpenAI · pasos de la guía oficial'],
 'Helium capture':['Capture Helium','Captura de Helium'], 'Screenshot':['Capture d’écran','Captura de pantalla'], 'Enlarge screenshot':['Agrandir la capture','Ampliar captura'], 'Enlarge video':['Agrandir la vidéo','Ampliar vídeo'],
 'Free accounts allow one custom connector. If Add is disabled, check your plan’s limit.':['Le forfait Free autorise un connecteur personnalisé. Si Ajouter est grisé, vérifie la limite de ton forfait.','El plan Free permite un conector personalizado. Si Añadir está desactivado, comprueba el límite de tu plan.'],
 'Availability depends on your plan and workspace permissions. These steps follow OpenAI’s guide; the signed-in form could not be verified in Helium.':['La disponibilité dépend de ton forfait et de ton espace de travail. Ces étapes suivent le guide OpenAI ; le formulaire connecté n’a pas pu être vérifié dans Helium.','La disponibilidad depende de tu plan y espacio de trabajo. Estos pasos siguen la guía de OpenAI; no se pudo verificar el formulario conectado en Helium.'],
 'Google currently lists these requirements: personal account, age 18+, US, English and Keep Activity on. Availability may change.':['Google indique actuellement : compte personnel, 18 ans et plus, États-Unis, anglais et activité conservée. La disponibilité peut évoluer.','Google indica actualmente: cuenta personal, 18 años o más, Estados Unidos, inglés y actividad guardada. La disponibilidad puede cambiar.'],
 'Button names can vary with your account’s language and plan.':['Les noms des boutons peuvent varier selon la langue et le forfait de ton compte.','Los nombres de los botones pueden variar según el idioma y el plan de tu cuenta.'],
 'Add student-mcp':['Ajoute student-mcp','Añade student-mcp'],
 'Fill in these values in the assistant’s form.':['Renseigne ces valeurs dans le formulaire de l’assistant.','Introduce estos valores en el formulario del asistente.'],
 'The MCP Server URL field takes the complete HTTPS link, including the /mcp/ path.':['Le champ MCP Server URL attend le lien HTTPS complet, avec le chemin /mcp/.','El campo MCP Server URL requiere el enlace HTTPS completo, incluida la ruta /mcp/.'],
 'Name':['Nom','Nombre'], 'Transport':['Transport','Transporte'], 'Server URL':['URL du serveur','URL del servidor'], 'Remote MCP server URL':['URL du serveur MCP distant','URL del servidor MCP remoto'], 'Authentication':['Authentification','Autenticación'], 'Description':['Description','Descripción'], 'Connection':['Connection','Connection'],
 'None':['Aucune','Ninguna'], 'None, if offered':['Aucune, si proposé','Ninguna, si se ofrece'],
 'Your complete public HTTPS link':['Ton lien HTTPS public complet','Tu enlace HTTPS público completo'],
 'My courses, deadlines and school files':['Mes cours, échéances et fichiers scolaires','Mis cursos, fechas de entrega y archivos escolares'],
 'Save the server, then allow the tools you want to use. Do not enter your school password.':['Enregistre le serveur, puis autorise les outils souhaités. Ne saisis pas ton mot de passe scolaire.','Guarda el servidor y autoriza las herramientas que quieras usar. No introduzcas tu contraseña escolar.'],

  'No sign in':['Aucune connexion','Sin inicio de sesión'],
  'No authentication':['Aucune authentification','Sin autenticación'],
  'Add':['Ajouter','Añadir'],
  'Connectors':['Connecteurs','Conectores'],
  'Claude · Add → Add custom connector':['Claude · Ajouter → Ajouter un connecteur personnalisé','Claude · Añadir → Añadir conector personalizado'],
 'Review the risk notice → I understand and want to continue → Create as a plugin. Check the tools discovered by ChatGPT.':['Lis l’avertissement → I understand and want to continue → Create as a plugin. Vérifie les outils détectés par ChatGPT.','Lee el aviso → I understand and want to continue → Create as a plugin. Comprueba las herramientas detectadas por ChatGPT.'],
 'Paste your complete link in MCP Server URL.':['Colle ton lien complet dans MCP Server URL.','Pega tu enlace completo en MCP Server URL.'],
 'Click Next, then review the security prompts.':['Clique sur Next, puis lis les consignes de sécurité.','Haz clic en Next y revisa los avisos de seguridad.'],
 'No school password is needed. If Gemini requests OAuth credentials, do not invent any: check the official guide. Review the security and privacy notice before connecting.':['Aucun mot de passe scolaire n’est nécessaire. Si Gemini demande des identifiants OAuth, n’en invente pas : consulte le guide officiel. Lis l’avertissement de sécurité et de confidentialité avant de te connecter.','No se necesita la contraseña escolar. Si Gemini solicita credenciales OAuth, no las inventes: consulta la guía oficial. Revisa el aviso de seguridad y privacidad antes de conectar.'],
 'The secret is already in your link. student-mcp does not provide an OAuth client ID or client secret.':['Le secret est déjà dans ton lien. student-mcp ne fournit pas de client ID ni de client secret OAuth.','El secreto ya está en tu enlace. student-mcp no proporciona un client ID ni un client secret de OAuth.'],
 'Ask your first question':['Pose ta première question','Haz tu primera pregunta'],
 'What are my deadlines this week?':['Quelles sont mes échéances cette semaine ?','¿Cuáles son mis fechas de entrega esta semana?'],
 'Enable student-mcp’s tools in a new conversation.':['Active les outils de student-mcp dans une nouvelle conversation.','Activa las herramientas de student-mcp en una nueva conversación.'],
 'In a conversation, click + → Connectors and enable student-mcp.':['Dans une conversation, clique sur + → Connecteurs et active student-mcp.','En una conversación, haz clic en + → Conectores y activa student-mcp.'],
 'Start a new conversation, type @ and select student-mcp.':['Ouvre une conversation, saisis @ et sélectionne student-mcp.','Abre una conversación, escribe @ y selecciona student-mcp.'],
 'After connecting, type @ in a conversation and select your custom app.':['Après la connexion, saisis @ dans une conversation et sélectionne ton application personnalisée.','Una vez conectado, escribe @ en una conversación y selecciona tu aplicación personalizada.'],
 'Your assistant should use student-mcp to check your courses. Approve only the tools and actions you recognise.':['Ton assistant devrait utiliser student-mcp pour consulter tes cours. N’autorise que les outils et actions que tu reconnais.','Tu asistente debería usar student-mcp para consultar tus cursos. Autoriza solo las herramientas y acciones que reconozcas.'],
 'If no tools appear, check that a school account is connected and enabled, and that student-mcp is still running.':['Si aucun outil n’apparaît, vérifie qu’un compte scolaire est connecté et activé, et que student-mcp fonctionne encore.','Si no aparece ninguna herramienta, comprueba que una cuenta escolar esté conectada y activada y que student-mcp siga funcionando.'],
 'Details and help':['Détails et aide','Detalles y ayuda'], 'Previous':['Précédent','Anterior'], 'Continue':['Continuer','Continuar'], 'Finish guide':['Terminer le guide','Terminar la guía'],
 'Set up a local assistant':['Configurer un assistant local','Configurar un asistente local'],
 'Use stdio when your assistant runs on this computer. No public link is needed.':['Utilise stdio si ton assistant fonctionne sur cet ordinateur. Aucun lien public n’est nécessaire.','Usa stdio si tu asistente funciona en este ordenador. No se necesita un enlace público.'],
 'Command':['Commande','Comando'], 'Arguments':['Arguments','Argumentos'],
 'Use the installed student-mcp executable. If it is not on PATH, enter its full path.':['Utilise l’exécutable student-mcp installé. S’il n’est pas dans le PATH, indique son chemin complet.','Usa el ejecutable student-mcp instalado. Si no está en PATH, introduce su ruta completa.'],
 'Choose Add server or Add custom connector.':['Choisis Ajouter un serveur ou Ajouter un connecteur personnalisé.','Elige Añadir servidor o Añadir conector personalizado.'],
 'Select stdio or Local command, not a remote URL.':['Choisis stdio ou Commande locale, pas une URL distante.','Elige stdio o Comando local, no una URL remota.'],
 'Do not pass a school password, session token or public link as an argument.':['Ne passe ni mot de passe scolaire, ni jeton de session, ni lien public en argument.','No pases contraseñas escolares, tokens de sesión ni enlaces públicos como argumentos.'],
 'Connect on this computer':['Connecte cet ordinateur','Conecta este ordenador'],
 'Set up the local connection':['Configure la connexion locale','Configura la conexión local'],
 'Claude Desktop can use student-mcp directly, without a public link.':['Claude Desktop peut utiliser student-mcp directement, sans lien public.','Claude Desktop puede usar student-mcp directamente, sin enlace público.'],
 'Gemini CLI can use student-mcp directly. This does not configure the Gemini website.':['Gemini CLI peut utiliser student-mcp directement. Cela ne configure pas le site Gemini.','Gemini CLI puede usar student-mcp directamente. Esto no configura el sitio web de Gemini.'],
 'Only Confirm setup changes a file. Other MCP servers are preserved and a backup is created.':['Seul Confirmer la configuration modifie un fichier. Les autres serveurs MCP sont conservés et une sauvegarde est créée.','Solo Confirmar configuración modifica un archivo. Los otros servidores MCP se conservan y se crea una copia de seguridad.'],
 'Restart your assistant':['Redémarre ton assistant','Reinicia tu asistente'],
 'Quit Claude Desktop completely and reopen it.':['Quitte complètement Claude Desktop, puis rouvre-le.','Cierra Claude Desktop por completo y vuelve a abrirlo.'],
 'Close and restart Gemini CLI.':['Ferme et relance Gemini CLI.','Cierra y reinicia Gemini CLI.'],
 'Run /mcp in Gemini CLI and check that student-mcp appears.':['Saisis /mcp dans Gemini CLI et vérifie que student-mcp apparaît.','Escribe /mcp en Gemini CLI y comprueba que aparezca student-mcp.'],
 'Approve only the tools and actions you recognise.':['N’autorise que les outils et actions que tu reconnais.','Autoriza solo las herramientas y acciones que reconozcas.']
});
Object.assign(translations,{
 'Which assistant do you use?':['Quel assistant utilises-tu ?','¿Qué asistente usas?'],
 'Your {service} account is connected.':['Ton compte {service} est connecté.','Tu cuenta de {service} está conectada.'],
 'Your school accounts are connected.':['Tes comptes scolaires sont connectés.','Tus cuentas educativas están conectadas.'],
 'An app on this computer':['Une appli sur cet ordinateur','Una aplicación en este ordenador'],
 'Set up later':['Configurer plus tard','Configurar más tarde'],
 'Resume setup':['Reprendre la configuration','Retomar la configuración'],
 'Add another account':['Ajouter un autre compte','Añadir otra cuenta'],
 'Choose a detected app, then confirm.':['Choisis une appli détectée, puis confirme.','Elige una aplicación detectada y confirma.'],
 'Connect {app}':['Connecte {app}','Conecta {app}'],
 'Keep this link private. Never paste it into a chat.':['Garde ce lien privé. Ne le colle jamais dans une conversation.','Guarda este enlace en privado. Nunca lo pegues en un chat.'],
 'Enable web access':['Activer l’accès web','Activar el acceso web'],
 'Web access is off. This assistant needs a private link to access your courses.':['L’accès web est désactivé. Cet assistant a besoin d’un lien privé pour accéder à tes cours.','El acceso web está desactivado. Este asistente necesita un enlace privado para acceder a tus cursos.'],
 'Web link unavailable':['Lien web indisponible','Enlace web no disponible'],
 'I’ve added the link':['J’ai ajouté le lien','Ya añadí el enlace'],
 'Try it now':['Faire un essai','Probar ahora'],
 'What assignments are due next?':['Quels sont mes prochains devoirs à rendre ?','¿Cuáles son mis próximas entregas?'],
 'Copy question':['Copier la question','Copiar la pregunta'],
 'Send this question in {app}, then come back here.':['Envoie cette question dans {app}, puis reviens ici.','Envía esta pregunta en {app} y vuelve aquí.'],
 'Did your assistant access your courses?':['Ton assistant a pu consulter tes cours ?','¿Tu asistente ha podido consultar tus cursos?'],
 'Yes, it works!':['Oui, ça marche !','¡Sí, funciona!'],
 'I need help':['J’ai besoin d’aide','Necesito ayuda'],
 'Check that student-mcp is enabled in your assistant and your computer is awake. Try asking it to list your courses.':['Vérifie que student-mcp est activé dans ton assistant et que ton ordinateur est allumé. Essaie de lui demander la liste de tes cours.','Comprueba que student-mcp esté activado en tu asistente y que tu ordenador esté encendido. Prueba a pedirle la lista de tus cursos.'],
 'Review setup':['Revoir la configuration','Revisar la configuración'],
 'Reload MCP in your assistant before trying.':['Recharge MCP dans ton assistant avant de faire l’essai.','Recarga MCP en tu asistente antes de probar.'],
 'This app is no longer set up. Choose it again to continue.':['Cette appli n’est plus configurée. Sélectionne-la à nouveau pour continuer.','Esta aplicación ya no está configurada. Vuelve a elegirla para continuar.'],
 'Copy failed. Select the text to copy it manually.':['La copie a échoué. Sélectionne le texte pour le copier manuellement.','No se pudo copiar. Selecciona el texto y cópialo manualmente.'],
 'Almost there!':['On y est presque !','¡Ya casi está!'],
 'Resume where you left off when you’re ready.':['Tu peux reprendre la configuration quand tu veux.','Puedes retomar la configuración cuando quieras.'],
 'You’re all set!':['Tout est prêt !','¡Todo listo!'],
 'Manage your accounts and assistant access here.':['Tu peux gérer tes comptes et les accès de tes assistants ici.','Aquí puedes gestionar tus cuentas y el acceso de tus asistentes.'],
 'Step 1 of 3':['Étape 1 sur 3','Paso 1 de 3'],
 'Step 2 of 3':['Étape 2 sur 3','Paso 2 de 3'],
 'Step 3 of 3':['Étape 3 sur 3','Paso 3 de 3'],
 'Paused':['En pause','En pausa'],
 'Find your school':['Cherche ton école','Busca tu institución'],
 'Choose your assistant':['Choisis ton assistant','Elige tu asistente'],
 'Your web link is ready':['Ton lien web est prêt','Tu enlace web está listo'],
 'Enter its name to find your school.':['Tape son nom pour trouver ton école.','Escribe su nombre para encontrar tu institución.'],
 'Open the guide for the web or an app on this computer.':['Ouvre le guide pour le web ou une appli sur cet ordinateur.','Abre la guía para la web o una aplicación de este ordenador.'],
 'Copy it into the settings of a trusted assistant.':['Copie-le dans les réglages d’un assistant de confiance.','Cópialo en los ajustes de un asistente de confianza.'],
 'Your services are paused':['Tes services sont en pause','Tus servicios están en pausa'],
 'Open a service and turn on an account.':['Ouvre un service et réactive un compte.','Abre un servicio y reactiva una cuenta.'],
 'Off · Only needed for web assistants':['Désactivé · Utile pour les assistants web','Desactivado · Solo para asistentes web'],
 'This account is paused. Turn it on to give your assistant access.':['Ce compte est en pause. Réactive-le pour donner accès à ton assistant.','Esta cuenta está en pausa. Reactívala para dar acceso a tu asistente.'],
 'Hide guide':['Masquer le guide','Ocultar la guía'],
 'Connected! Your assistant can use this account.':['C’est branché ! Ton assistant a accès à ce compte.','¡Conectado! Tu asistente puede usar esta cuenta.'],
 'Connect your {service} account so your assistant can find your courses.':['Connecte ton compte {service} pour que ton assistant retrouve tes cours.','Conecta tu cuenta {service} para que tu asistente encuentre tus cursos.'],
 'School':['Établissement','Institución'],
 'Other school':['Autre établissement','Otra institución'],
 'Choose your school’s platform, then enter its sign-in address.':['Choisis la plateforme de ton établissement, puis saisis son adresse de connexion.','Elige la plataforma de tu institución y escribe su dirección de acceso.'],
 'Choose the platform for your school.':['Choisis la plateforme de ton établissement.','Elige la plataforma de tu institución.'],
 'Search by name':['Rechercher par nom','Buscar por nombre'],
 'Back to browser sign-in':['Retour à la connexion par navigateur','Volver al inicio de sesión en el navegador'],
 'Your school’s site will open in your browser.':['Le site de ton établissement s’ouvrira dans ton navigateur.','El sitio de tu institución se abrirá en el navegador.'],
});
const toolDescriptions={
 moodle_status:['Vérifie la connexion Moodle et indique le site et le compte associés au jeton.','Comprueba la conexión a Moodle e indica el sitio y la cuenta asociados al token.'],
 moodle_my_courses:['Liste les cours inscrits avec leurs identifiants, noms et dates. Les cours masqués ou terminés sont exclus sauf si include_hidden est activé.','Enumera los cursos inscritos con identificadores, nombres y fechas. Excluye los cursos ocultos o finalizados salvo que se active include_hidden.'],
 moodle_search:['Recherche les noms, sections et consignes. Les pistes issues des PDF déjà étudiés sont indiquées séparément. Suivez continuation et vérifiez partial/errors.','Busca nombres, secciones e instrucciones. Las pistas de los PDF ya estudiados se muestran aparte. Sigue continuation y revisa partial/errors.'],
 moodle_course_content:['Vue bornée par pages (6 sections), sous-sections incluses, URL directe et dates. group_only filtre selon les restrictions de groupe Moodle (uservisible), sans deviner d’après les noms. sectionid sélectionne une section. detail=full donne les consignes complètes et accepte query pour ne renvoyer que les éléments trouvés ; suivez nextPage.','Vista limitada por páginas (6 secciones), incluidas subsecciones, URL directa y fechas. group_only filtra según las restricciones de grupo de Moodle (uservisible), sin adivinar por nombres. sectionid selecciona una sección. detail=full da las instrucciones completas y acepta query para devolver solo los elementos encontrados; sigue nextPage.'],
 moodle_resources:['Liste les pages, fichiers, liens, dossiers et livres avec leur section Moodle (id et nom). Pour l’arbre complet d’une semaine, utilisez moodle_course_content.','Enumera páginas, archivos, enlaces, carpetas y libros con su sección de Moodle (id y nombre). Para el árbol completo de una semana, usa moodle_course_content.'],
 moodle_file:['Télécharge l’original via fileurl. Pour étudier, text ou images envoie le texte et chaque page en image (4 pages par défaut, 8 maximum). Office est converti localement en PDF dans un environnement isolé, sinon renvoyé en blocs texte avec limites explicites. Les tableurs restent des cellules. Réutilisez documentId comme document_id pour le même compte pendant 5 minutes. find recherche le texte ; suivez nextPageFrom. Les jetons restent privés.','Descarga el original mediante fileurl. Para estudiar, text o images envía texto y una imagen de cada página (4 por defecto, 8 máximo). Office se convierte localmente a PDF de forma aislada; si no está disponible, devuelve bloques de texto con limitaciones explícitas. Las hojas de cálculo conservan las celdas. Reutiliza documentId como document_id para la misma cuenta durante 5 minutos. find busca texto; sigue nextPageFrom. Los tokens siguen privados.'],
 moodle_assignments:['Résume les devoirs (titre, cours, date limite, statut) et leur submissionStatus. Par défaut, statut seulement pour les devoirs ouverts ou dus sous 14 jours, avec cache 3 min ; full_status=true pour tout. Consultez statusesMissing.','Resume las tareas (título, curso, fecha límite, estado) y su submissionStatus. Por defecto, solo tareas abiertas o con vencimiento en 14 días, con caché de 3 min; full_status=true para todas. Revisa statusesMissing.'],
 moodle_assignment_status:['Affiche un état cohérent du rendu et de la notation : statut, date de remise, canSubmit et sa raison, fichiers déposés. assignid est l’id du devoir ; un cmid est aussi accepté et résolu.','Muestra un estado coherente de entrega y calificación: estado, fecha de envío, canSubmit y su motivo, archivos enviados. assignid es el id de la tarea; también se acepta y resuelve un cmid.'],
 moodle_quizzes:['Liste les quiz visibles, avec filtre facultatif par identifiants de cours.','Enumera los cuestionarios visibles, con un filtro opcional por identificadores de curso.'],
 moodle_quiz_status:['Affiche les tentatives, la meilleure note et les conditions d’accès d’un quiz.','Muestra los intentos, la mejor nota y las condiciones de acceso de un cuestionario.'],
 moodle_grades:['Affiche les notes et les vrais poids Moodle (éléments ou rapport utilisateur), avec le total Moodle. Si aucun poids n’est fourni, weightsAvailable=false et la réponse le dit ; aucun poids n’est inventé.','Muestra las notas y los pesos reales de Moodle (elementos o informe de usuario), con el total de Moodle. Si no hay pesos, weightsAvailable=false y la respuesta lo indica; no se inventa ninguno.'],
 moodle_calendar:['Affiche le calendrier Moodle à venir, avec filtre facultatif par cours.','Muestra el calendario de Moodle próximo, con un filtro opcional por curso.'],
 moodle_deadlines:['Rassemble les échéances des devoirs, quiz et événements Moodle, triées par date. include_expired inclut aussi les éléments déjà échus dans la fenêtre.','Reúne las fechas límite de tareas, cuestionarios y eventos de Moodle, ordenadas por fecha. include_expired incluye también los elementos ya vencidos en la ventana.'],
 moodle_announcements:['Affiche les annonces récentes des cours, en texte brut, des plus récentes aux plus anciennes.','Muestra los anuncios recientes de los cursos en texto plano, del más reciente al más antiguo.'],
 moodle_forums:['Liste les forums des cours, y compris les annonces et les discussions.','Enumera los foros de los cursos, incluidos los de anuncios y debate.'],
 moodle_forum_discussions:['Liste les discussions récentes d’un forum.','Enumera los debates recientes de un foro.'],
 moodle_forum_posts:['Lit les messages d’une discussion à l’aide de discussionid.','Lee las publicaciones de un debate mediante discussionid.'],
 moodle_notifications:['Affiche le nombre de notifications non lues et les notifications Moodle récentes.','Muestra el número de notificaciones sin leer y las notificaciones recientes de Moodle.'],
 moodle_messages:['Affiche les conversations privées et le nombre de messages non lus.','Muestra las conversaciones privadas y el número de mensajes sin leer.'],
 moodle_conversation_messages:['Lit les messages d’une conversation privée.','Lee los mensajes de una conversación privada.'],
 moodle_completion:['Affiche l’état d’achèvement des activités d’un cours.','Muestra el estado de finalización de las actividades de un curso.'],
 moodle_api_functions:['Liste les fonctions Web Service Moodle que le jeton du compte peut appeler : nom exact, description, type lecture/écriture. À utiliser seulement si aucun outil moodle_* dédié ne couvre la demande, puis vérifier les paramètres avec moodle_api_schema.','Enumera las funciones de servicio web de Moodle que el token de la cuenta puede llamar: nombre exacto, descripción y tipo lectura/escritura. Úsala solo si ninguna herramienta moodle_* dedicada cubre la tarea y luego revisa los parámetros con moodle_api_schema.'],
 moodle_api_schema:['Décrit une fonction Web Service Moodle du catalogue embarqué : paramètres, obligatoires ou non, et type lecture/écriture. Décrit la fonction, pas ton établissement : le catalogue peut différer de la version Moodle du site et ne prouve pas que le jeton peut l’appeler.','Describe una función de servicio web de Moodle del catálogo incluido: parámetros, obligatorios o no, y tipo lectura/escritura. Describe la función, no tu centro: el catálogo puede diferir de la versión de Moodle del sitio y no demuestra que el token pueda usarla.'],
 moodle_api_call:['Appelle n’importe quelle fonction Web Service Moodle par son nom exact. Privilégie les outils moodle_* dédiés ; trouve un nom avec moodle_api_functions et ses paramètres avec moodle_api_schema. Peut modifier les données scolaires : annonce le changement et demande confirmation avant toute écriture.','Llama a cualquier función de servicio web de Moodle por su nombre exacto. Usa primero las herramientas moodle_* dedicadas; busca un nombre con moodle_api_functions y sus parámetros con moodle_api_schema. Puede modificar datos académicos: anuncia el cambio y pide confirmación antes de escribir.'],
 moodle_recent_grades:['Dernières notes d’évaluations datées des cours actuels, par ordre chronologique inverse. Exclut les notes sans date et indique les erreurs par cours ; les dates correspondent à la correction, pas à la publication.','Últimas calificaciones de evaluaciones con fecha en cursos actuales, de la más reciente a la más antigua. Excluye notas sin fecha e indica errores por curso; las fechas son de corrección, no de publicación.'],
 moodle_course_updates:['Modifications des activités d’un cours depuis un horodatage Unix : fichiers, réglages, notes et forums signalés par Moodle. Ne constitue pas un journal complet.','Cambios en las actividades de un curso desde una marca de tiempo Unix: archivos, ajustes, notas y foros registrados por Moodle. No es un registro completo.'],
 omnivox_status:['Vérifie le compte Omnivox / Léa connecté.','Comprueba la cuenta conectada de Omnivox / Léa.'],
 omnivox_my_courses:['Liste les cours Omnivox / Léa du trimestre actuel. Les valeurs course_id sont des chaînes, pas des nombres.','Enumera los cursos de Omnivox / Léa del período actual. Los valores de course_id son cadenas, no números.'],
 omnivox_schedule:['Affiche l’horaire hebdomadaire statique de l’étudiant.','Muestra el horario semanal estático del estudiante.'],
 omnivox_course_documents:['Liste les métadonnées des documents Léa d’un cours ; utilisez omnivox_file pour lire un fichier.','Enumera los metadatos de los documentos de Léa de un curso; usa omnivox_file para leer un archivo.'],
 omnivox_assignments:['Liste les devoirs Omnivox. Sans course_id, résume tous les cours.','Enumera las tareas de Omnivox. Sin course_id, resume todos los cursos.'],
 omnivox_grades:['Affiche les notes Omnivox. Sans course_id, résume tous les cours.','Muestra las notas de Omnivox. Sin course_id, resume todos los cursos.'],
 omnivox_final_grades:['Affiche les notes finales par cours et la cote R dans Omnivox. Pour le relevé officiel, consultez le bulletin.','Muestra las notas finales por curso y la puntuación R en Omnivox. Para el expediente oficial, consulta el boletín.'],
 omnivox_calendar:['Affiche le calendrier courant ; omnivox_calendar_page et omnivox_calendar_month offrent la pagination et le choix du mois.','Muestra el calendario actual; omnivox_calendar_page y omnivox_calendar_month ofrecen paginación y selección de mes.'],
 omnivox_deadlines:['Rassemble les échéances Léa à venir, triées par date. Passez course_ids pour limiter le parcours.','Reúne las próximas fechas límite de Léa, ordenadas por fecha. Pasa course_ids para limitar el recorrido.'],
 omnivox_terms:['Découvre les identifiants de trimestre disponibles et le trimestre courant.','Descubre los identificadores de período disponibles y el período actual.'],
 omnivox_documents_summary:['Résume les nouveaux documents par cours, sans télécharger les fichiers.','Resume los documentos nuevos por curso, sin descargar archivos.'],
 omnivox_assignment_detail:['Détaille un devoir : consignes, échéance et fichiers de remise ou de correction.','Detalla una tarea: instrucciones, fecha límite y archivos de entrega o corrección.'],
 omnivox_announcements:['Compte les annonces par cours, sans afficher leur contenu.','Cuenta los anuncios por curso, sin mostrar su contenido.'],
 omnivox_course_announcements:['Affiche le texte des annonces d’un cours.','Muestra el texto de los anuncios de un curso.'],
 omnivox_absences:['Liste les absences par cours avec dates et heures.','Enumera las ausencias por curso con fechas y horas.'],
 omnivox_teachers:['Liste les enseignants des cours de l’étudiant.','Enumera los docentes de los cursos del estudiante.'],
 omnivox_teacher_detail:['Affiche les coordonnées et disponibilités publiées d’un enseignant.','Muestra los datos de contacto y la disponibilidad publicada de un docente.'],
 omnivox_websites:['Résume les sites Web d’enseignants ; peut contenir des compteurs, pas les liens.','Resume los sitios web de docentes; puede contener contadores, no enlaces.'],
 omnivox_schedule_week:['Affiche l’horaire d’une semaine précise à partir du lundi week_start.','Muestra el horario de una semana concreta desde el lunes week_start.'],
 omnivox_calendar_page:['Affiche une page du calendrier avec offset, type, trimestre et filtres de cours.','Muestra una página del calendario con offset, tipo, período y filtros de curso.'],
 omnivox_calendar_month:['Affiche le calendrier à partir du mois month_start.','Muestra el calendario a partir del mes month_start.'],
 omnivox_cancelled_classes:['Liste les avis de cours annulés.','Enumera los avisos de clases canceladas.'],
 omnivox_notifications:['Affiche les compteurs du tableau de bord, sans masquer les notifications.','Muestra los contadores del panel, sin ocultar notificaciones.'],
 omnivox_services:['Liste les modules disponibles et leur état bloqué ou en maintenance.','Enumera los módulos disponibles y su estado bloqueado o en mantenimiento.'],
 omnivox_college_news:['Affiche les dernières nouvelles de l’établissement, avec une limite bornée.','Muestra las últimas noticias de la institución, con un límite acotado.'],
 omnivox_communities:['Liste les communautés et les filtres de calendrier disponibles.','Enumera las comunidades y los filtros de calendario disponibles.'],
 omnivox_college_events:['Affiche les cartes d’événements de l’établissement rendues par le serveur.','Muestra las tarjetas de eventos de la institución renderizadas por el servidor.'],
 omnivox_college_documents:['Liste les documents, messages et contrats officiels, métadonnées seulement.','Enumera documentos, mensajes y contratos oficiales, solo metadatos.'],
 omnivox_forms:['Liste les formulaires en ligne sans les ouvrir ni les remplir.','Enumera los formularios en línea sin abrirlos ni responderlos.'],
 omnivox_mio_folders:['Liste les dossiers MIO avec les compteurs lus et non lus.','Enumera las carpetas MIO con contadores leídos y no leídos.'],
 omnivox_mio_messages:['Affiche une page de messages d’un dossier MIO.','Muestra una página de mensajes de una carpeta MIO.'],
 omnivox_mio_message:['Lit un message MIO complet, ses destinataires et ses pièces jointes, sans le marquer lu.','Lee un mensaje MIO completo, sus destinatarios y adjuntos, sin marcarlo como leído.'],
 omnivox_mio_search:['Recherche du texte dans un dossier MIO.','Busca texto en una carpeta MIO.'],
 omnivox_mio_contacts:['Liste les contacts MIO enregistrés ou récents, sans envoyer de message.','Enumera los contactos MIO guardados o recientes, sin enviar mensajes.'],
 omnivox_mio_people:['Recherche des destinataires dans l’annuaire MIO.','Busca destinatarios en el directorio MIO.'],
 omnivox_file:['Télécharge un document Léa ou MIO original dans la limite configurée. text ou images envoie texte et images de toutes les pages sélectionnées (4 par défaut, 8 maximum). Office : PDF local isolé, sinon blocs texte avec limites. Réutilisez documentId comme document_id pour le même compte ; suivez nextPageFrom.','Descarga un documento original de Léa o MIO dentro del límite configurado. text o images envía texto e imágenes de todas las páginas seleccionadas (4 por defecto, 8 máximo). Office: PDF local aislado o bloques de texto con limitaciones. Reutiliza documentId como document_id para la misma cuenta; sigue nextPageFrom.'],
 omnivox_mio_send:['Envoie, répond, répond à tous ou transfère un message à des destinataires explicites (écriture).','Envía, responde, responde a todos o reenvía un mensaje a destinatarios explícitos (escritura).'],
 omnivox_mio_move:['Classe un message dans une catégorie personnalisée ou retire sa catégorie (écriture).','Clasifica un mensaje en una categoría personalizada o quita su categoría (escritura).'],
 omnivox_mio_flags:['Définit les indicateurs favori et à relire d’un message (écriture).','Define los indicadores destacado y releer de un mensaje (escritura).'],
 omnivox_mio_delete:['Déplace un message vers la corbeille (écriture).','Mueve un mensaje a la papelera (escritura).'],
 omnivox_mio_delete_permanently:['Supprime définitivement un message, sans corbeille (écriture irréversible).','Elimina un mensaje de forma permanente, sin papelera (escritura irreversible).'],
 omnivox_mio_restore:['Restaure un message depuis la corbeille (écriture).','Restaura un mensaje desde la papelera (escritura).'],
 omnivox_mio_mark_read:['Marque un message comme lu ; ne permet pas de le remettre non lu (écriture).','Marca un mensaje como leído; no permite volver a no leído (escritura).'],
 omnivox_mio_folder_create:['Crée une catégorie MIO personnalisée (écriture).','Crea una categoría MIO personalizada (escritura).'],
 omnivox_mio_folder_rename:['Renomme une catégorie MIO personnalisée (écriture).','Renombra una categoría MIO personalizada (escritura).'],
 omnivox_mio_folder_delete:['Supprime une catégorie MIO en choisissant une catégorie de transfert ou aucune (écriture).','Elimina una categoría MIO eligiendo una categoría de transferencia o ninguna (escritura).'],
 omnivox_notification_dismiss:['Masque une notification du tableau de bord (écriture).','Oculta una notificación del panel (escritura).'],
 omnivox_assignment_mark_consulted:['Enregistre la consultation d’un devoir, sans déposer de fichier (écriture).','Registra la consulta de una tarea, sin subir archivos (escritura).'],
 brightspace_status:['Vérifie le compte Brightspace / myCourses connecté.','Comprueba la cuenta conectada de Brightspace / myCourses.'],
 brightspace_my_courses:['Liste une page des cours Brightspace de l’étudiant. Utilisez PagingInfo.Bookmark si HasMoreItems est vrai.','Enumera una página de cursos de Brightspace del estudiante. Usa PagingInfo.Bookmark si HasMoreItems es verdadero.'],
 brightspace_course_content:['Affiche la table des matières et les ressources d’un cours. Utilisez l’Id d’un sujet fichier (pas celui d’un module) comme topicid dans brightspace_file.','Muestra el índice y los recursos de un curso. Usa el Id de un tema de archivo (no el de un módulo) como topicid en brightspace_file.'],
 brightspace_file:['Télécharge l’original avec courseid et topicid. text ou images envoie le texte et chaque page en image (4 pages par défaut, 8 maximum). Office : conversion PDF locale isolée, sinon blocs texte avec limites ; tableurs en cellules. Réutilisez documentId comme document_id pour le même compte ; suivez nextPageFrom. Aucun lien externe téléchargé ; jetons et cookies restent privés.','Descarga el original con courseid y topicid. text o images envía texto y una imagen de cada página (4 por defecto, 8 máximo). Office: conversión local aislada a PDF o bloques de texto con limitaciones; hojas de cálculo en celdas. Reutiliza documentId como document_id para la misma cuenta; sigue nextPageFrom. No descarga enlaces externos; tokens y cookies siguen privados.'],
 brightspace_grades:['Affiche les notes visibles de l’étudiant dans un cours Brightspace.','Muestra las notas visibles del estudiante en un curso de Brightspace.'],
 brightspace_assignments:['Liste les dossiers de remise des devoirs d’un cours, avec leurs dates d’échéance. Pour une vue globale, utilisez brightspace_deadlines.','Enumera las carpetas de entrega de tareas de un curso con sus fechas límite. Para una vista general, usa brightspace_deadlines.'],
 brightspace_assignment_status:['Affiche un dossier de remise, les travaux déposés et les commentaires reçus.','Muestra una carpeta de entrega, los trabajos enviados y los comentarios recibidos.'],
 brightspace_assignment_submit:['Dépose un fichier dans un dossier de devoir. Fournissez courseid et folderid, puis exactement une source : path (fichier local sur l’hôte student-mcp), content_base64 avec filename, ou text. comment est facultatif. Confirmez avec l’utilisateur avant tout dépôt : cette action est irréversible pour le cours. Maximum 12 Mo.','Entrega un archivo en una carpeta de tareas. Indica courseid y folderid, y exactamente una fuente: path (archivo local en el equipo student-mcp), content_base64 con filename, o text. comment es opcional. Confirma con el usuario antes de entregar: esta acción es irreversible para el curso. Máximo 12 MB.'],
 brightspace_quizzes:['Liste les quiz d’un cours, avec leurs dates d’échéance, d’ouverture et de clôture.','Enumera los cuestionarios de un curso con sus fechas de vencimiento, inicio y cierre.'],
 brightspace_quiz_status:['Affiche la définition d’un quiz et les tentatives de l’étudiant si disponibles.','Muestra la definición de un cuestionario y los intentos del estudiante, si están disponibles.'],
 brightspace_calendar:['Affiche les événements du calendrier à venir. courseid filtre un cours ; days vaut 60 par défaut.','Muestra los próximos eventos del calendario. courseid filtra un curso; days vale 60 por defecto.'],
 brightspace_deadlines:['Affiche les prochaines échéances des devoirs, quiz et événements, triées par date.','Muestra las próximas fechas límite de tareas, cuestionarios y eventos, ordenadas por fecha.'],
 brightspace_news:['Liste les annonces d’un cours Brightspace.','Enumera los anuncios de un curso de Brightspace.'],
 brightspace_api_versions:['Affiche les versions de l’API prises en charge par l’établissement, sans garantir les permissions du compte.','Muestra las versiones de la API compatibles con la institución, sin garantizar los permisos de la cuenta.'],
 brightspace_discussion_forums:['Liste les forums de discussion visibles d’un cours.','Enumera los foros de debate visibles de un curso.'],
 brightspace_discussion_topics:['Liste les sujets visibles d’un forum.','Enumera los temas visibles de un foro.'],
 brightspace_discussion_posts:['Lit une page de messages d’un sujet. pageNumber commence à 1 ; pageSize vaut 50 par défaut (100 maximum). Parcourez les pages suivantes jusqu’à ce qu’elles soient vides.','Lee una página de publicaciones de un tema. pageNumber empieza en 1; pageSize vale 50 por defecto (máximo 100). Recorre las siguientes páginas hasta que estén vacías.'],
 brightspace_discussion_post:['Lit un message de discussion.','Lee una publicación de un debate.'],
 brightspace_discussion_post_create:['Publie un nouveau fil ou une réponse (parentpostid). Texte brut uniquement, sans pièces jointes ni messages anonymes ; les sujets de groupe ne sont pas pris en charge. Écriture autorisée requise : demandez confirmation avant de publier.','Publica un nuevo hilo o una respuesta (parentpostid). Solo texto plano, sin adjuntos ni publicaciones anónimas; no admite temas de grupo. Requiere permiso de escritura: pide confirmación antes de publicar.'],
 brightspace_discussion_post_delete:['Supprime un message si le compte y est autorisé. Action destructive : ne réessayez pas automatiquement ; demandez confirmation.','Elimina una publicación si la cuenta tiene permiso. Acción destructiva: no vuelvas a intentarlo automáticamente; pide confirmación.'],
 brightspace_discussion_read_status:['Marque un message de discussion comme lu ou non lu (écriture).','Marca una publicación de debate como leída o no leída (escritura).'],
 brightspace_content_due:['Affiche une page de contenus prévus encore à faire, hors exemptions. Utilisez Next/bookmark pour les pages suivantes.','Muestra una página de contenidos programados aún pendientes, sin exenciones. Usa Next/bookmark para las páginas siguientes.'],
 brightspace_content_recent:['Liste les sujets de cours récemment consultés.','Enumera los temas del curso visitados recientemente.'],
 brightspace_content_bookmarks:['Lit les sujets enregistrés en favoris ; ne crée pas de favoris.','Lee los temas guardados como marcadores; no crea marcadores.'],
 brightspace_content_completion:['Affiche le total des contenus terminés et requis de l’étudiant.','Muestra el total de contenidos completados y obligatorios del estudiante.'],
 brightspace_course_overview:['Affiche la présentation du cours et les métadonnées de ses pièces jointes.','Muestra el resumen del curso y los metadatos de sus archivos adjuntos.'],
 brightspace_content_topic:['Affiche les détails d’un sujet de contenu.','Muestra los detalles de un tema de contenido.'],
 brightspace_search:['Recherche les titres et URL dans la table des matières accessible d’un cours. Ne recherche ni le texte intégral des PDF ni tous les cours.','Busca títulos y URL en el índice accesible de un curso. No busca en el texto completo de los PDF ni en todos los cursos.'],
 brightspace_grade_final:['Affiche la note finale calculée de l’étudiant, si l’établissement l’a publiée.','Muestra la nota final calculada del estudiante, si la institución la ha publicado.'],
 brightspace_grade_value:['Affiche la note d’un élément et les commentaires visibles.','Muestra la nota de un elemento y los comentarios visibles.'],
 brightspace_grade_categories:['Liste les catégories de notes visibles, selon les permissions du compte.','Enumera las categorías de notas visibles, según los permisos de la cuenta.'],
 brightspace_course_updates:['Affiche les compteurs de nouveautés d’un cours, pas les courriels privés.','Muestra los contadores de novedades de un curso, no los correos privados.'],
 brightspace_alerts:['Affiche une page des alertes de l’utilisateur, avec pagination. Ne comprend pas les courriels privés.','Muestra una página de alertas del usuario, con paginación. No incluye correos privados.'],
 brightspace_my_groups:['Affiche une page des groupes de l’étudiant. Nécessite LP 1.64.','Muestra una página de los grupos del estudiante. Requiere LP 1.64.'],
 brightspace_groups_available:['Affiche une page des groupes ouverts à l’inscription. Nécessite LP 1.64 ; n’inscrit pas l’étudiant.','Muestra una página de grupos disponibles para inscribirse. Requiere LP 1.64; no inscribe al estudiante.'],
 brightspace_group_categories:['Liste les catégories de groupes visibles d’un cours.','Enumera las categorías de grupos visibles de un curso.'],
 brightspace_category_groups:['Liste les groupes visibles d’une catégorie et leurs inscriptions, si autorisées.','Enumera los grupos visibles de una categoría y sus inscripciones, si están permitidas.'],
 brightspace_group_join:['Inscrit uniquement l’étudiant connecté à un groupe, si ses permissions le permettent. L’accès peut être refusé même si le groupe est visible.','Inscribe solo al estudiante conectado en un grupo, si sus permisos lo permiten. Puede denegarse el acceso aunque el grupo sea visible.'],
 brightspace_group_leave:['Retire uniquement l’inscription de l’étudiant connecté à un groupe, si autorisé (écriture).','Elimina solo la inscripción del estudiante conectado en un grupo, si está permitido (escritura).'],
 brightspace_my_sections:['Liste les sections du cours auxquelles l’étudiant appartient.','Enumera las secciones del curso a las que pertenece el estudiante.'],
 brightspace_classlist:['Affiche les participants visibles d’un cours, sous réserve des règles de confidentialité de l’établissement.','Muestra los participantes visibles de un curso, según las reglas de privacidad de la institución.'],
 brightspace_checklists:['Liste les listes de contrôle d’un cours, sans l’état de validation de l’étudiant.','Enumera las listas de verificación de un curso, sin el estado de progreso del estudiante.'],
 brightspace_checklist_items:['Liste les éléments d’une liste de contrôle ; ne les marque pas comme terminés.','Enumera los elementos de una lista de verificación; no los marca como completados.'],
 brightspace_surveys:['Liste les sondages visibles, sans y répondre ni les soumettre.','Enumera las encuestas visibles, sin responderlas ni enviarlas.'],
 brightspace_news_item:['Lit une annonce complète et les métadonnées de ses pièces jointes.','Lee un anuncio completo y los metadatos de sus archivos adjuntos.'],
 brightspace_news_dismiss:['Masque une annonce pour l’étudiant connecté (écriture).','Oculta un anuncio para el estudiante conectado (escritura).'],
 brightspace_news_restore:['Réaffiche une annonce masquée ; ne restaure pas une annonce supprimée du cours.','Vuelve a mostrar un anuncio oculto; no restaura un anuncio eliminado del curso.'],
 brightspace_course_pin:['Épingle un cours parmi les inscriptions de l’étudiant (écriture).','Fija un curso entre las inscripciones del estudiante (escritura).'],
 brightspace_course_unpin:['Désépingle un cours parmi les inscriptions de l’étudiant (écriture).','Desfija un curso de las inscripciones del estudiante (escritura).'],
 brightspace_my_profile:['Affiche le profil personnel de l’étudiant, sans ses identifiants de connexion.','Muestra el perfil personal del estudiante, sin sus credenciales de acceso.'],
 brightspace_my_locale:['Affiche les préférences de langue et de région du compte.','Muestra las preferencias de idioma y región de la cuenta.'],
 brightspace_notification_channels:['Liste les canaux disponibles pour recevoir des notifications.','Enumera los canales disponibles para recibir notificaciones.'],
 brightspace_notification_subscriptions:['Liste les abonnements de l’étudiant pour un canal de notification.','Enumera las suscripciones del estudiante para un canal de notificaciones.'],
 brightspace_notification_subscribe:['Abonne le compte connecté à un type de message sur un canal de notification (écriture).','Suscribe la cuenta conectada a un tipo de mensaje en un canal de notificaciones (escritura).'],
 brightspace_notification_unsubscribe:['Désabonne le compte connecté d’un type de message sur un canal de notification (écriture).','Cancela la suscripción de la cuenta conectada a un tipo de mensaje en un canal de notificaciones (escritura).'],
 ecoledirecte_status:['Vérifie le compte EcoleDirecte connecté.','Comprueba la cuenta conectada de EcoleDirecte.'],
 ecoledirecte_homework:['Affiche le cahier de texte EcoleDirecte. Sans date, liste les devoirs à faire ; avec une date, détaille une journée.','Muestra el cuaderno de textos de EcoleDirecte. Sin fecha, enumera los deberes pendientes; con una fecha, detalla un día.'],
 ecoledirecte_timetable:['Affiche l’emploi du temps EcoleDirecte entre deux dates, 7 jours par défaut (31 maximum).','Muestra el horario de EcoleDirecte entre dos fechas, 7 días por defecto (máximo 31).'],
 ecoledirecte_grades:['Affiche les notes, moyennes par période et matières d’EcoleDirecte.','Muestra las notas, medias por período y materias de EcoleDirecte.'],
 pronote_status:['Vérifie le compte Pronote connecté.','Comprueba la cuenta conectada de Pronote.'],
 pronote_homework:['Affiche le cahier de textes Pronote entre deux dates, 14 jours par défaut (60 maximum).','Muestra el cuaderno de textos de Pronote entre dos fechas, 14 días por defecto (máximo 60).'],
 pronote_timetable:['Affiche l’emploi du temps Pronote entre deux dates, 7 jours par défaut (31 maximum).','Muestra el horario de Pronote entre dos fechas, 7 días por defecto (máximo 31).'],
 pronote_grades:['Affiche les notes et moyennes Pronote pour une période ; sans période, utilise le trimestre en cours.','Muestra las notas y medias de Pronote para un período; sin período, usa el trimestre actual.']
};
function t(text){
 if(language==='en')return text;
 const index=language==='fr'?0:1;
 if(translations[text])return translations[text][index];
 const connect=text.match(/^Connect to (Moodle|Omnivox|Brightspace|Canvas)$/);
 if(connect)return (index===0?'Se connecter à ':'Conectar con ')+connect[1];
 const service=text.match(/^(Moodle|Omnivox|Brightspace|Canvas) (manage connection|connect)$/);
 if(service)return service[1]+' — '+(service[2]==='connect'?['Se connecter','Conectar'][index]:['Gérer la connexion','Gestionar conexión'][index]);
 const help=text.match(/^(Hide|Show)( help for)? (.+)$/);
 if(help)return (help[1]==='Hide'?['Masquer','Ocultar'][index]:['Afficher','Mostrar'][index])+(help[2]?[' l’aide pour ',' ayuda para '][index]:' ')+t(help[3]);
 const emailPrompt=text.match(/^Enter the 6-digit security code sent by email(?: to (.+))?\.$/);
 if(emailPrompt)return (index===0?'Saisissez le code de sécurité à 6 chiffres envoyé par courriel':'Introduce el código de seguridad de 6 dígitos enviado por correo')+(emailPrompt[1]?(index===0?' à ':' a ')+emailPrompt[1]:'')+'.';
 return text;
}
function localize(screen){
 const walker=document.createTreeWalker(screen,NodeFilter.SHOW_TEXT);
 while(walker.nextNode()){
  const node=walker.currentNode;
  if(node.parentElement.closest('.account-row-title,.profile-label,.link-detail,.notice,.hint,[data-server-text]'))continue;
  const text=node.textContent.trim();
  if(text)node.textContent=node.textContent.replace(text,t(text));
 }
 for(const el of screen.querySelectorAll('[aria-label],[placeholder]'))for(const attr of ['aria-label','placeholder']){
  if(el.hasAttribute(attr)&&!el.hasAttribute('data-account'))el.setAttribute(attr,t(el.getAttribute(attr)));
 }
}
const languageNames={fr:'Français',es:'Español',en:'English'};
function updateLanguageControl(){
 document.documentElement.lang=language;
 document.title=t('Student MCP');
 const settingsButton=$('settings-button');settingsButton.setAttribute('aria-label',t('Settings'));settingsButton.title=t('Settings');
 $('settings-menu').setAttribute('aria-label',t('Settings'));$('settings-heading').textContent=t('Preferences');
 $('language-button').setAttribute('aria-label',`${t('Language')} · ${languageNames[language]}`);$('language-label').textContent=t('Language');
 $('language-menu').setAttribute('aria-label',t('Language'));$('language-heading').textContent=t('Language');
 $('language-value').textContent=languageNames[language];
 const back=$('language-back');back.setAttribute('aria-label',t('Back to settings'));back.title=t('Back to settings');
 $('theme-label').textContent=t('Appearance');$('theme-value').textContent=t(theme==='dark'?'Dark':'Light');
 const themeToggle=$('theme-toggle');themeToggle.setAttribute('aria-label',t('Dark mode'));themeToggle.checked=theme==='dark';
 $('personal-label').textContent=t('Personal instructions');$('personal-heading').textContent=t('Personal instructions');
 $('personal-input').placeholder=t('Example: Keep answers short and cite the page for each source.');
 const personalBack=$('personal-back');personalBack.setAttribute('aria-label',t('Back'));personalBack.title=t('Back');
 updatePersonalControl(false);
 $('tuto-dialog').querySelector('[data-tuto-close]').setAttribute('aria-label',t('Close'));
 $('tuto-prev').setAttribute('aria-label',t('Previous'));
 for(const label of document.querySelectorAll('[data-help-label]'))label.textContent=t(label.dataset.helpLabel);
 $('lightbox').setAttribute('aria-label',t('Screenshot'));
 $('changelog').setAttribute('aria-label',t('What’s new'));$('changelog-title').textContent=t('What’s new');$('changelog').querySelector('[data-changelog-close]').setAttribute('aria-label',t('Close'));
 $('lightbox').querySelector('[data-lightbox-close]').setAttribute('aria-label',t('Close'));
 for(const button of document.querySelectorAll('[data-language]'))button.setAttribute('aria-pressed',String(button.dataset.language===language));
}
function closeLanguageMenu(restoreFocus=false){
 const menu=$('language-menu');
 if(menu&&!menu.hidden){menu.hidden=true;$('language-button').setAttribute('aria-expanded','false');$('settings-menu').classList.remove('show-language')}
 if(restoreFocus)$('language-button')?.focus();
}
function openLanguageMenu(){
 $('language-menu').hidden=false;$('language-button').setAttribute('aria-expanded','true');$('settings-menu').classList.add('show-language');
 $('language-menu').querySelector('[aria-pressed="true"]')?.focus();
}
function personalText(raw){
 const text=raw.replace(/\r\n?/g,'\n');
 if(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F]/.test(text))return {error:'Personal instructions cannot contain control characters other than line breaks and tabs.'};
 return {value:text.trim()};
}
function updatePersonalControl(forceValue=false){
 const input=$('personal-input');if(!input)return;
 if(forceValue&&input.value!==personalInstructions.draft)input.value=personalInstructions.draft;
 const raw=input.value??'',count=$('personal-count');
 if(count){count.textContent=`${raw.length} / ${MAX_PERSONAL_INSTRUCTIONS}`;count.classList.toggle('is-over',raw.length>MAX_PERSONAL_INSTRUCTIONS)}
 const {value,error}=personalText(raw);
 const tooLong=value!==undefined&&value.length>MAX_PERSONAL_INSTRUCTIONS;
 const invalid=tooLong?'Personal instructions must be at most 2000 characters.':error||'';
 const changed=!!invalid||value!==personalInstructions.saved;
 const entryState=personalInstructions.busy?'saving':changed?'draft':personalInstructions.saved?'saved':'empty';
 $('personal-button').dataset.state=entryState;
 $('personal-summary').textContent=t({saving:'Saving…',draft:'Unsaved draft',saved:'Instructions saved',empty:'For your assistants'}[entryState]);
 $('personal-button').title=`${t('Personal instructions')} · ${$('personal-summary').textContent}`;
 input.setAttribute('aria-invalid',String(!!invalid));
 const status=$('personal-status');
 if(status){
  const message=invalid||personalInstructions.status;
  status.textContent=message?t(message):'';
  status.classList.toggle('is-error',!!invalid||personalInstructions.error);
  status.classList.toggle('is-saved',!invalid&&!personalInstructions.error&&personalInstructions.status==='Saved');
 }
 const save=$('personal-save');
 if(save){save.textContent=t(personalInstructions.busy?'Saving…':'Save');save.disabled=personalInstructions.busy||!!invalid||!changed}
}
function updatePersonalFromState(value){
 const next=typeof value==='string'?value:'';
 if(personalInstructions.busy||next===personalInstructions.saved)return;
 if(personalInstructions.draft===personalInstructions.saved)personalInstructions.draft=next;
 personalInstructions.saved=next;personalInstructions.status='';personalInstructions.error=false;
 updatePersonalControl(true);
}
function closePersonalMenu(restoreFocus=false){
 const menu=$('personal-menu');
 if(menu.open){menu.close();$('personal-button').setAttribute('aria-expanded','false')}
 if(restoreFocus)$('personal-button')?.focus();
}
function openPersonalMenu(){
 closeSettings();
 updatePersonalControl(true);
 $('personal-button').setAttribute('aria-expanded','true');
 $('personal-menu').showModal();
}
$('personal-menu').addEventListener('cancel',e=>{e.preventDefault();closePersonalMenu(true)});
async function savePersonalInstructions(){
 if(personalInstructions.busy)return;
 const input=$('personal-input'),{value,error}=personalText(input.value);
 if(error||value.length>MAX_PERSONAL_INSTRUCTIONS){updatePersonalControl(false);return}
 if(value===personalInstructions.saved)return;
 if(document.activeElement===$('personal-save'))input.focus({preventScroll:true});
 const submitted=input.value;
 personalInstructions.draft=submitted;personalInstructions.busy=true;personalInstructions.status='';personalInstructions.error=false;
 updatePersonalControl(false);
 try{
  const result=await api('/action',{action:'personal_instructions',text:value});
  personalInstructions.saved=typeof result.personal_instructions==='string'?result.personal_instructions:value;
  personalInstructions.version++;
  if(personalInstructions.draft===submitted){
   personalInstructions.draft=personalInstructions.saved;personalInstructions.status='Saved';
  }
 }catch(err){personalInstructions.status=err.message;personalInstructions.error=true}
 finally{
  personalInstructions.busy=false;updatePersonalControl(true);
 }
}
function closeSettings(restoreFocus=false){
 closeLanguageMenu();
 const menu=$('settings-menu');if(menu&&!menu.hidden){menu.hidden=true;$('settings-button').setAttribute('aria-expanded','false')}
 if(restoreFocus)$('settings-button')?.focus();
}
function openSettings(){
 closePersonalMenu();
 $('settings-menu').hidden=false;$('settings-button').setAttribute('aria-expanded','true');$('language-button').focus();
}
function closeOutsideMenus(target){
 if(!target.closest('#settings-button,#settings-menu'))closeSettings();
}
function applyTheme(){
 if(document.documentElement){document.documentElement.dataset=document.documentElement.dataset||{};document.documentElement.dataset.theme=theme;}
 storage.set('student-mcp.theme',theme)
 updateLanguageControl();
}
applyTheme();
$('theme-toggle').addEventListener('change',e=>{theme=e.target.checked?'dark':'light';applyTheme()});
$('personal-input').addEventListener('input',()=>{
 personalInstructions.draft=$('personal-input').value;personalInstructions.status='';personalInstructions.error=false;
 updatePersonalControl(false);
});
document.addEventListener('click',e=>{
 if(e.target.closest('#settings-button')){if($('settings-menu').hidden)openSettings();else closeSettings(true);return}
 if(e.target.closest('#language-back')){closeLanguageMenu(true);return}
 if(e.target.closest('#personal-back')){closePersonalMenu(true);return}
 if(e.target.closest('#personal-button')){openPersonalMenu();return}
 if(e.target.closest('#personal-save')){savePersonalInstructions();return}
 const choice=e.target.closest('[data-language]');
 if(choice){language=choice.dataset.language;languageVersion++;const selected=language;storage.set('student-mcp.language',language);updateLanguageControl();render();closeSettings(true);languageSave=languageSave.catch(()=>{}).then(()=>api('/action',{action:'language',language:selected})).catch(error=>{state.notice={text:error.message,error:true};render()});return}
 if(e.target.closest('#language-button')){if($('language-menu').hidden)openLanguageMenu();else closeLanguageMenu(true);return}
 const tutoEntry=e.target.closest('[data-tuto-open]');if(tutoEntry){closeSettings();openTuto(tutoEntry);return}
 const helpLink=e.target.closest('#settings-menu a');if(helpLink){closeSettings();return}
 closeOutsideMenus(e.target);
 if(!e.target.closest('#language-menu')&&!e.target.closest('#language-button')&&!$('language-menu').hidden)closeLanguageMenu();
});
$('lightbox').addEventListener('close',()=>{
 document.body.classList.remove('lightbox-open');
 const trigger=[...document.querySelectorAll('[data-lightbox]')].find(button=>button.dataset.lightbox===$('lightbox').dataset.trigger);
 const video=$('lightbox-video');video.pause();video.hidden=true;video.removeAttribute('src');
 $('lightbox-image').hidden=false;$('lightbox-image').removeAttribute('src');trigger?.focus({preventScroll:true});
});
document.addEventListener('keydown',e=>{
 if(e.key!=='Escape')return;
 if($('personal-menu').open){e.preventDefault();closePersonalMenu(true)}
 else if(!$('language-menu').hidden){e.preventDefault();closeLanguageMenu(true)}
 else if(!$('settings-menu').hidden){e.preventDefault();closeSettings(true)}
});
document.addEventListener('focusin',e=>closeOutsideMenus(e.target));
updateLanguageControl();
const state={screen:'home',service:'',assistant:'',assistantStatus:null,assistantBusy:false,assistantConfirm:false,assistantRemoveConfirm:false,accountId:'',editing:false,renaming:false,accounts:[],homePlatforms:false,homeMissing:false,draft:{},visible:{},help:{},tunnel:'Idle',link:'',localLink:'',public:false,local:true,autostart:false,notice:null,busy:false,verification:null,health:null,manualLogin:false,browserLogin:null,confirmDisconnect:false,schoolIndex:-1};
const toolCatalogs={};
async function loadTools(service){
 if(toolCatalogs[service]?.loading||toolCatalogs[service]?.tools)return;
 toolCatalogs[service]={loading:true};render();
 try{const result=await api('/tools/'+encodeURIComponent(service));toolCatalogs[service]={tools:result.tools}}
 catch{toolCatalogs[service]={error:true}}
 if(state.screen==='tools'&&state.service===service)render();
}
function toolsScreen(){
 const catalog=toolCatalogs[state.service];
 const content=catalog?.error?`<div class="notice error" role="alert">${t('Could not load tools.')}</div><button class="full-button secondary" data-tools-retry>Retry</button>`:!catalog?.tools?'<p class="busy" role="status">Loading tools…</p>':catalog.tools.length?`<div class="tools-list">${catalog.tools.map(tool=>{
  const translated=language!=='en'&&toolDescriptions[tool.name]?.[language==='fr'?0:1];
  return `<article class="tool-card"><h2>${esc(tool.name)}</h2><p lang="${translated?language:'en'}" data-server-text>${esc(translated||tool.description)}</p></article>`
 }).join('')}</div>`:'<p class="subtitle">No tools available.</p>';
 return `<section><header class="tools-heading">${pageNav('service','Back to '+names[state.service])}<h1>MCP tools</h1><p class="subtitle">${names[state.service]}${catalog?.tools?' · '+catalog.tools.length:''}</p></header>${content}</section>`;
}
const assistantInfo={
 chatgpt:{name:'ChatGPT',accent:'#0f9d78',settings:'https://chatgpt.com/plugins',guide:'https://developers.openai.com/plugins/deploy/connect-chatgpt'},
 claude:{name:'Claude',accent:'#c96442',local:true,settings:'https://claude.ai/customize/connectors',guide:'https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp'},
 grok:{name:'Grok',accent:'#1d1d1f',settings:'https://grok.com/',guide:'https://docs.x.ai/grok/connectors'},
 gemini:{name:'Gemini',accent:'#3b82f6',local:true,settings:'https://gemini.google.com/apps',guide:'https://support.google.com/gemini/answer/17209137?hl=en&co=GENIE.Platform%3DDesktop'}
};
const assistantJourney={step:0};
const localAssistants={mode:'web',items:null,scanning:false,error:null,selected:null,pending:null};
// Only the first account creates this checkpoint. The full dashboard remains
// the normal route for existing users and for anyone who chooses "later".
const firstSetup={progress:null,revision:0,saving:false,clip:0,adding:false,finished:false};
let firstRunSkipped=storage.get('student-mcp.first-run-skipped')==='1';
function showSetup(progress){
 firstSetup.progress=progress;
 firstSetup.clip=0;
 firstSetup.adding=false;
 localAssistants.selected=null;
 Object.assign(state,{draft:{},visible:{},help:{},schoolIndex:-1,homePlatforms:false,homeMissing:false,
  notice:null,editing:false,manualLogin:false,renaming:false,confirmDisconnect:false,verification:null});
 const active=state.accounts.some(account=>account.enabled!==false);
 state.screen=progress&&!progress.deferred&&active?'onboarding':'home';
 const needsScan=progress?.step==='local'||(progress?.step==='try_local'&&!localAssistants.items?.some(app=>app.assistant===progress.assistant&&app.configured));
 if(state.screen==='onboarding'&&needsScan&&!localAssistants.scanning&&!localAssistants.items)preloadAssistants();
}
async function saveSetup(progress){
 if(firstSetup.saving||state.assistantBusy||state.busy)return;
 firstSetup.saving=true;
 firstSetup.revision++;
 try{
  const result=await api('/action',{action:'onboarding',progress});
  firstSetup.finished=progress===null;
  showSetup(result.onboarding);
 }catch(error){state.notice={text:error.message,error:true}}
 finally{firstSetup.saving=false;firstSetup.revision++;render()}
}
function setupChoice(){
 const choices=Object.entries(assistantInfo).map(([id,info])=>
  `<button data-setup="web" data-app="${id}"><img src="/assets/${id}.png" alt="">${info.name}</button>`).join('');
 return `<div class="setup-choices">
  <div class="setup-web-apps" role="group" aria-label="${t('Web')}">${choices}</div>
  <button class="setup-computer" data-setup="local">${icon('laptop')}${t('An app on this computer')}${icon('back')}</button>
 </div>`;
}
function setupLinkMessage(){
 switch(publicMessage()){
  case 'Off':return t('Web access is off. This assistant needs a private link to access your courses.');
  case 'Unavailable':return t('Web link unavailable');
  default:return homeLinkText(false);
 }
}
function setupWebLink(){
 if(publicLinkReady())return `<div class="setup-copy">${copyLinkButton('assistant',{label:'Copy link'})}
  <span>${t('Keep this link private. Never paste it into a chat.')}</span></div>`;
 const message=publicMessage(),off=message==='Off',retry=message==='Unavailable';
 return `<div class="setup-link-state" role="status">
  <span>${setupLinkMessage()}</span>
  ${off||retry?`<button class="full-button secondary" data-setup="enable" ${state.busy?'disabled':''}>${t(off?'Enable web access':'Retry')}</button>`:''}
 </div>`;
}
function setupWeb(id){
 const clip=assistantGuide(id,firstSetup.clip),ready=publicLinkReady(),message=publicMessage(),off=message==='Off',retry=message==='Unavailable';
 const linkControls=ready?`${copyLinkButton('assistant',{label:'Copy link'})}${guideOpen(id)}`:'';
 const action=ready
  ? `<button class="full-button primary" data-setup="try">${t('I’ve added the link')}${icon('back')}</button>`
  : `<button class="full-button primary" data-setup="enable" ${state.busy?'disabled':''}>${t(off?'Enable web access':'Retry')}</button>`;
 const note=ready?t('Keep this link private. Never paste it into a chat.'):retry?t(setupLinkMessage()):'';
 return `<div class="setup-guide">
  <div class="assistant-workspace assistant-journey">
   <article class="setup-stage" id="setup-stage">
    <h2 class="sr-only" id="setup-title" tabindex="-1">${t(clip.title)}</h2>
    <div class="setup-content">${clip.content}</div>
    <nav class="video-steps" aria-label="${t('Setup steps')}">
     <button class="icon-button" type="button" data-guide-previous aria-label="${t('Previous')}" ${firstSetup.clip===0?'disabled':''}>${icon('back')}</button>
     <span aria-live="polite">${firstSetup.clip+1} / 2</span>
     <button class="icon-button" type="button" data-guide-next aria-label="${t('Continue')}" ${firstSetup.clip===1?'disabled':''}>${icon('back')}</button>
    </nav>
   </article>
  </div>
  <div class="setup-guide-actions">${linkControls}${action}</div>
  ${note?`<p class="setup-guide-note"${retry?' role="status"':''}>${note}</p>`:''}
 </div>`;
}
function setupQuestion(id,local){
 const app=local?localAssistants.items?.find(item=>item.assistant===id):assistantInfo[id];
 if(local&&!app?.configured){
  if(localAssistants.scanning||localAssistants.pending)return `<div class="setup-columns setup-question-local" role="status">${t('Checking local setup…')}</div>`;
  return `<div class="setup-columns setup-question-local"><p role="alert">${esc(localAssistants.error||t('This app is no longer set up. Choose it again to continue.'))}</p>
   <button class="full-button secondary" data-setup="back">${t('Review setup')}</button></div>`;
 }
 const restart=local&&app.reload!=='automatic'?t(app.reload==='mcp'?'Reload MCP in your assistant before trying.':'Restart the assistant to finish setup.'):'';
 const disabled=!local&&!publicLinkReady();
 const video=local?'':`<div class="assistant-workspace assistant-journey">
  <article class="setup-stage" id="setup-stage">
   <h2 class="sr-only" id="setup-title" tabindex="-1">${t(assistantGuide(id,2).title)}</h2>
   <div class="setup-content">${assistantGuide(id,2).content}</div>
   <nav class="video-steps" aria-label="${t('Setup steps')}">
    <button class="icon-button" type="button" data-guide-previous aria-label="${t('Previous')}" disabled>${icon('back')}</button>
    <span aria-live="polite">3 / 3</span>
    <button class="icon-button" type="button" data-guide-next aria-label="${t('Continue')}" disabled>${icon('back')}</button>
   </nav>
  </article>
 </div>`;
 return `<div class="${local?'setup-columns setup-question-local':'setup-guide setup-guide-try'}">
  ${video}
  <div class="setup-instructions">
   <p>${restart?restart+' ':''}${esc(t('Send this question in {app}, then come back here.').replace('{app}',app.name))}</p>
   <div class="setup-question"><p>${t('What assignments are due next?')}</p>${copyLinkButton('question',{label:'Copy question'})}</div>
   ${disabled?setupWebLink():''}
   <p>${t('Did your assistant access your courses?')}</p>
   <button class="full-button primary" data-setup="finish" ${disabled?'disabled':''}>${icon('check')}${t('Yes, it works!')}</button>
   <details class="setup-help"><summary>${t('I need help')}</summary>
    <p>${t('Check that student-mcp is enabled in your assistant and your computer is awake. Try asking it to list your courses.')}</p>
    <button class="full-button secondary" data-setup="back">${t('Review setup')}</button>
   </details>
  </div>
 </div>`;
}
function onboardingScreen(){
 const {step,assistant}=firstSetup.progress;
 const choosing=step==='choose',trying=step==='try_web'||step==='try_local';
 const active=state.accounts.filter(account=>account.enabled!==false);
 const success=active.length===1?t('Your {service} account is connected.').replace('{service}',names[active[0].service]):t('Your school accounts are connected.');
 const title=choosing?t('Which assistant do you use?'):trying?t('Ask your first question'):step==='web'?
  t('Connect {app}').replace('{app}',assistantInfo[assistant].name):t('On this computer');
 const content=choosing?setupChoice():trying?setupQuestion(assistant,step==='try_local'):step==='web'?setupWeb(assistant):localAppsScreen();
 const face=trying?'clin-doeil':choosing?'sourire':'curieux';
 return `<section class="first-setup" data-stage="${step}">
  <header class="setup-coach">
   ${choosing?'':`<button class="back" data-setup="back" aria-label="${t('Back')}">${icon('back')}</button>`}
   <img class="setup-milo" src="${tutoFaces[face]}" alt="">
   <div class="coach-copy">
    <div class="coach-progress">${t(trying?'Step 3 of 3':'Step 2 of 3')}<span aria-hidden="true"><i></i><i></i><i></i></span></div>
    <h1 class="coach-title" id="first-setup-title" tabindex="-1">${title}</h1>
    ${choosing||step==='local'?`<p class="coach-text">${choosing?success:t('Choose a detected app, then confirm.')}</p>`:''}
   </div>
  </header>
  ${content}${notice()}
  <footer class="setup-footer"><button data-setup="later">${t('Set up later')}</button></footer>
 </section>`;
}
function setupAction(button){
 if(firstSetup.saving||state.assistantBusy||state.busy)return;
 const {step,assistant}=firstSetup.progress;
 switch(button.dataset.setup){
  case 'web':return saveSetup({step:'web',assistant:button.dataset.app});
  case 'local':return saveSetup({step:'local'});
  case 'enable':return send({action:'links',local:state.local,public:true,retry:true});
  case 'try':return saveSetup({step:'try_web',assistant});
  case 'try-local':return saveSetup({step:'try_local',assistant:localAssistants.selected});
  case 'finish':return saveSetup(null);
  case 'later':return saveSetup({...firstSetup.progress,deferred:true});
  case 'back':
   if(step==='try_web')return saveSetup({step:'web',assistant});
   if(step==='try_local')return saveSetup({step:'local'});
   return saveSetup({step:'choose'});
  case 'add':
   firstSetup.adding=true;
   state.screen='add-school';state.draft={};state.notice=null;render();
   $('school-find').focus();return;
 }
}
function assistantModes(){return `<nav class="assistant-modes" aria-label="${t('Choose a local app or the web.')}">${['web','local'].map(mode=>`<button data-assistant-mode="${mode}" aria-pressed="${localAssistants.mode===mode}" ${state.assistantBusy?'disabled':''}>${t(mode==='web'?'Web':'On this computer')}</button>`).join('')}</nav>`}
function assistantSwitcher(){return `<nav class="assistant-switcher" aria-label="${t('Your assistant')}">${Object.entries(assistantInfo).map(([id,info])=>`<button data-assistant="${id}" aria-pressed="${state.assistant===id}" aria-label="${t('Set up '+info.name)}"><img src="/assets/${id}.png" alt=""><span>${info.name}</span></button>`).join('')}</nav>`}
function copyLinkButton(target,{label='Copy',disabled=false}={}){
 const onHome=target==='home';
 return `<button class="copy-pill${onHome?' copy-home':''}" type="button" data-copy="${target}" ${onHome?`aria-label="${t('Copy link')}"`:''} ${disabled?'disabled':''}>
  <span class="copy-state">${icon('copy')}${t(label)}</span>
  <span class="copy-state copy-success">${icon('check')}${t('Copied')}</span>
 </button>`;
}
const copyFeedbackTimers=new WeakMap();
function publicGuideLink(label='Your public link'){const ready=publicLinkReady();return `<div class="setup-link"><div><span class="setup-link-label">${t(label)}</span>${ready?`<code>${esc(state.link)}</code>`:`<span>${t(publicMessage())}</span>`}</div>${ready?copyLinkButton('assistant',{label:'Copy link'}):`<button class="copy-pill" data-screen="links">${t('Open link settings')}</button>`}</div>${state.public?'':`<p class="setup-note">${t('Your public link is not ready. Open link settings and turn on From the web.')}</p>`}`}
function guideMedia(media,caption){
 const label=esc(t(caption)),reduce=window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
 if(media.video){
  const src='/assets/'+media.video+'.mp4',poster='/assets/'+media.video+'.png';
   const video=`<video class="guide-shot" data-guide-video="${media.video}" ${reduce?'':'autoplay'} muted playsinline preload="metadata" poster="${poster}" width="1920" height="1080" aria-label="${label}"><source src="${src}" type="video/mp4"></video>`;
   return `<figure class="guide-capture is-video"><button class="guide-shot-link" type="button" data-lightbox="${src}" data-lightbox-type="video" data-lightbox-poster="${poster}" aria-label="${t('Enlarge video')}">${video}</button></figure>`;
 }
 const path='/assets/'+media.image+'.webp';
 return `<figure class="guide-capture"><button class="guide-shot-link" type="button" data-lightbox="${path}" aria-label="${t('Enlarge screenshot')}"><img class="guide-shot" src="${path}" alt="${label}" width="1440" height="1080" loading="lazy" decoding="async"></button></figure>`;
}
function guideCapture(file,caption){return guideMedia({image:file},caption)}
 function guideFields(fields){return `<dl class="journey-fields">${fields.map(([label,value])=>`<div class="journey-field"><dt>${t(label)}</dt><dd>${esc(t(value))}</dd></div>`).join('')}</dl>`}
 function guidePath(items){return `<ol class="guide-path" aria-label="${t('Click path')}">${items.map(text=>`<li><span data-server-text>${esc(t(text))}</span></li>`).join('')}</ol>`}
function guideOpen(id){return `<a class="full-button primary guide-link" href="${assistantInfo[id].settings}" target="_blank" rel="noopener noreferrer">${t('Open '+assistantInfo[id].name+' settings')} <span aria-hidden="true">↗</span></a>`}
 const localLogos={
  claude:'/assets/claude.png',codex:'/assets/chatgpt.png',gemini:'/assets/gemini.png','grok-build':'/assets/grok.png',
  ...Object.fromEntries(['claude-code','opencode','cursor','vscode','windsurf','qwen','pi','omp','kiro','amp','crush','devin','hermes','antigravity','command-code','deepseek-harness','freebuff','kilo','kimi','minimax-code','muse','openclaw','ori','t3code'].map(id=>[id,`/assets/local-${id}.png`]))
 };
function localAppCard(app){
 const selected=localAssistants.selected===app.assistant,mark=app.name.replace(/[^A-Za-z0-9]/g,'').slice(0,2),logo=localLogos[app.assistant];
 const visual=logo?`<img class="local-app-logo" src="${logo}" alt="" width="128" height="128" loading="${app.detected?'eager':'lazy'}">`:`<span class="local-app-mark" aria-hidden="true">${esc(mark)}</span>`;
 const status=app.configured?`<span class="local-app-state">${icon('check')}${t('Configured')}</span>`:
  app.detected&&!selected?`<span class="local-app-add">${icon('plus')}</span>`:'';
 const tryLocal=app.configured&&state.screen==='onboarding';
 const action=tryLocal?'Try it now':app.configured?(state.assistantBusy?'Removing…':'Remove setup'):(state.assistantBusy?'Connecting…':'Confirm setup');
 const command=tryLocal?'data-setup="try-local"':`data-assistant-${app.configured?'remove':'confirm'}="${esc(app.assistant)}"`;
 return `<li class="local-app-item${selected?' is-selected':''}${app.configured?' is-ready':''}">
  <button class="local-app-card" data-local-assistant="${esc(app.assistant)}" aria-pressed="${selected}" ${!app.detected||state.assistantBusy||localAssistants.scanning?'disabled':''}>
   ${visual}<span class="local-app-name"${selected?' id="local-selected-name"':''}>${esc(app.name)}</span>${status}
  </button>
  ${selected?`<button class="local-inline-action ${app.configured&&!tryLocal?'is-remove':'is-setup'}" ${command} aria-describedby="local-selected-name" ${state.assistantBusy?'disabled':''}>${t(action)}</button>`:''}
 </li>`;
}
function localAppsScreen(){
 const items=localAssistants.items||[],found=items.filter(app=>app.detected),missing=items.filter(app=>!app.detected);
 const {scanning,error}=localAssistants,scanLabel=t(scanning?'Scanning…':'Scan again');
 const empty=!scanning&&!error&&localAssistants.items&&!found.length;
 const hasContent=error||empty||items.length;
 const expanded=document.querySelector('.other-apps')?.open;
 return `<section class="local-apps${hasContent?' has-content':''}" aria-labelledby="local-apps-title">
  <header class="local-apps-head">
   <h2 id="local-apps-title">${t('Detected apps')}</h2>
   <button class="local-scan" data-assistant-scan title="${scanLabel}" aria-label="${scanLabel}" ${scanning?'aria-disabled="true"':''} ${state.assistantBusy?'disabled':''}>${icon('refresh')}<span>${scanLabel}</span></button>
  </header>
  ${error?`<p class="local-scan-error" role="alert">${esc(error)}</p>`:''}
  <div role="status">${scanning?`<span class="sr-only">${scanLabel}</span>`:''}${empty?`<p class="local-note">${t('No supported local app was found.')}</p>`:''}</div>
  ${found.length?`<ul class="local-app-list">${found.map(localAppCard).join('')}</ul>`:''}
  ${missing.length?`<details class="other-apps"${expanded?' open':''}><summary id="other-apps-title">${t('Not detected apps')} (${missing.length})${icon('chevron')}</summary><ul class="local-app-list is-muted">${missing.map(localAppCard).join('')}</ul></details>`:''}
 </section>`;
}

async function fetchAssistants(){
 const result=await api('/assistants');
 localAssistants.items=result.assistants;
 localAssistants.error=null;
}
function localViewVisible(){
 return (state.screen==='assistant'&&localAssistants.mode==='local')||
  (state.screen==='onboarding'&&(firstSetup.progress?.step==='local'||firstSetup.progress?.step==='try_local'));
}
function preloadAssistants(){
 if(localAssistants.items)return Promise.resolve(localAssistants.items);
 if(localAssistants.pending)return localAssistants.pending;
 const pending=(async()=>{
  localAssistants.error=null;
  try{await fetchAssistants()}
  catch(error){if(!localAssistants.items)localAssistants.error=error.message}
  finally{
   if(localAssistants.pending===pending)localAssistants.pending=null;
   if(localViewVisible()&&!localAssistants.scanning)render();
  }
 })();
 localAssistants.pending=pending;
 return pending;
}
async function scanAssistants({renderStart=true}={}){
 if(localAssistants.scanning||state.assistantBusy)return;
 if(localAssistants.pending)await localAssistants.pending;
 if(localAssistants.scanning||state.assistantBusy)return;
 // Local scans finish in milliseconds; keep one visible turn so feedback never flashes.
 const started=Date.now(),minimumScanMs=900;
 localAssistants.scanning=true;localAssistants.error=null;localAssistants.selected=null;state.assistantConfirm=false;
 if(renderStart)render();
 try{await fetchAssistants()}catch(error){localAssistants.error=error.message}
 finally{
  const remaining=minimumScanMs-(Date.now()-started);
  if(remaining>0)await new Promise(resolve=>setTimeout(resolve,remaining));
  localAssistants.scanning=false;
  if(state.screen==='assistant'||state.screen==='onboarding')render();
 }
}
function assistantGuide(id,step=assistantJourney.step){
 const part=['menu','form','chat'][step];
 const captions={menu:{grok:'Grok · + → Connectors → Manage connectors',claude:'Claude · Add → Add custom connector',chatgpt:'ChatGPT · Add → Add custom MCP server',gemini:'Gemini · Connectors → + Custom'},form:{grok:'Grok · Add MCP Server',claude:'Claude · Add custom connector',chatgpt:'ChatGPT · Add custom MCP server',gemini:'Gemini · Connect to an MCP server'},chat:{grok:'Write in the message field',claude:'Write in the message field',chatgpt:'Write in the message field',gemini:'Write in the message field'}};
 return {title:['Open the connector settings','Add student-mcp','Ask your first question'][step],content:guideMedia({video:`guide-${id}-${part}`},captions[part][id])};
}
function assistantHeader(local){
 return `<header class="assistant-heading">${pageNav('home','Back to services')}<h1>${t('Set up an assistant')}</h1></header>
  <div class="assistant-toolbar">${assistantModes()}${local?'':assistantSwitcher()+guideOpen(state.assistant)}</div>`;
}
function assistantScreen(){
 const id=state.assistant,step=assistantJourney.step,local=localAssistants.mode==='local',heading=assistantHeader(local);
 if(local)return `<section class="local-setup">${heading}${localAppsScreen()}${notice()}</section>`;
 const guide=assistantGuide(id);
  return `<section style="--accent:var(--accent-${id});--accent-strong:var(--accent-${id}-strong)">${heading}<div class="assistant-workspace assistant-journey"><article class="setup-stage" id="setup-stage"><h2 class="sr-only" id="setup-title" tabindex="-1">${t(guide.title)}</h2><div class="setup-content">${guide.content}</div><nav class="video-steps" aria-label="${t('Setup steps')}">
   <button class="icon-button" type="button" data-guide-previous aria-label="${t('Previous')}" ${step===0?'disabled':''}>${icon('back')}</button>
   <span aria-live="polite">${step+1} / 3</span>
   <button class="icon-button" type="button" data-guide-next aria-label="${t('Continue')}" ${step===2?'disabled':''}>${icon('back')}</button>
  </nav></article></div>${notice()}</section>`;
}
// Use the centered web guide as the reference even when its toolbar wraps.
// Measure only the header and the 16:9 frame, without loading a second video.
function alignLocalSetup(){
 const local=document.querySelector('.local-setup');
 if(!local)return;
 const guide=document.createElement('section');
 guide.className='assistant-measure';
 guide.inert=true;
 guide.innerHTML=assistantHeader(false)+'<div class="assistant-journey"></div>';
 local.before(guide);
 const offset=guide.getBoundingClientRect().top-local.parentElement.getBoundingClientRect().top;
 guide.remove();
 local.style.marginTop=`${offset}px`;
}
window.addEventListener('resize',alignLocalSetup);
async function openAssistant(id){if(!assistantInfo[id]||state.assistantBusy)return;localAssistants.mode='web';state.assistant=id;assistantJourney.step=0;state.assistantStatus=null;state.assistantConfirm=false;state.assistantRemoveConfirm=false;state.notice=null;state.screen='assistant';render()}
async function configureAssistant(id){
 if(state.assistantBusy||localAssistants.selected!==id||localAssistants.items.find(app=>app.assistant===id)?.configured)return;
 state.assistantBusy=true;state.notice=null;render();
 try{
  const status=await api('/action',{action:'assistant_setup',assistant:id});
  state.assistantStatus=status;state.assistantConfirm=false;
  localAssistants.items=localAssistants.items.map(app=>app.assistant===id?{...app,...status}:app);
 }catch(error){state.notice={text:error.message,error:true}}
 finally{state.assistantBusy=false}
 if(state.screen==='onboarding'&&firstSetup.progress?.step==='local'){
  if(!state.notice?.error&&state.assistantStatus?.configured)return saveSetup({step:'try_local',assistant:id});
  render();
  document.querySelector('[data-assistant-confirm]')?.focus({preventScroll:true});
 }
 if(state.screen==='assistant'){
  render();
  // Announce the configured app without moving keyboard focus to Remove.
  document.querySelector(state.notice?.error?'[data-assistant-confirm]':'.is-selected .local-app-card')?.focus({preventScroll:true});
 }
}
async function removeAssistant(id){
 if(state.assistantBusy||localAssistants.selected!==id||!localAssistants.items.find(app=>app.assistant===id)?.configured)return;
 state.assistantBusy=true;state.notice=null;render();
 try{
  const status=await api('/action',{action:'assistant_remove',assistant:id});
  state.assistantStatus=status;
  localAssistants.items=(localAssistants.items||[]).map(app=>app.assistant===id?{...app,...status}:app);
  state.assistantRemoveConfirm=false;
 }catch(error){state.notice={text:error.message,error:true}}
 finally{state.assistantBusy=false;if(state.screen==='assistant'){render();document.querySelector(`[data-local-assistant="${id}"]`)?.focus({preventScroll:true})}}
}
async function api(path,data){
 const response=await fetch(path,{method:data?'POST':'GET',headers:{Authorization:'Bearer '+key,'Content-Type':'application/json'},body:data?JSON.stringify(data):undefined});
 const text=await response.text();let value={};
 if(text){try{value=JSON.parse(text)}catch{throw Error(t('Request failed'))}}
 if(!response.ok)throw Error(value.error||t('Request failed'));
 return value;
}
const serviceIds=['moodle','omnivox','brightspace','canvas','ecoledirecte','pronote'];
const names={moodle:'Moodle',omnivox:'Omnivox',brightspace:'Brightspace',canvas:'Canvas',ecoledirecte:'EcoleDirecte',pronote:'Pronote'};
// Annuaire des portails publics. Les établissements qui partagent un portail
// peuvent figurer comme alias dans la même entrée.
const schools=[
 {n:'Acadia University',s:'moodle',u:'https://moodle.acadiau.ca',a:'acadia university acadiau'},
 {n:'Algonquin College',s:'brightspace',u:'https://brightspace.algonquincollege.com',a:'algonquin college ottawa algonquincollege'},
 {n:'Arizona State University',s:'canvas',u:'https://canvas.asu.edu',a:'arizona state university asu'},
 {n:'Athabasca University',s:'brightspace',u:'https://learning.athabascau.ca',a:'athabasca university athabascau'},
 {n:'Baylor University',s:'canvas',u:'https://baylor.instructure.com',a:'baylor university'},
 {n:"Bishop's University",s:'moodle',u:'https://moodle.ubishops.ca',a:'bishops bishop university ubishops'},
 {n:'Boise State University',s:'canvas',u:'https://boisestatecanvas.instructure.com',a:'boise state university boisestate'},
 {n:'Bordeaux INP',s:'moodle',u:'https://moodle.bordeaux-inp.fr',a:'bordeaux inp'},
 {n:'Bow Valley College',s:'brightspace',u:'https://d2l.bowvalleycollege.ca',a:'bow valley college calgary bowvalleycollege'},
 {n:'Brandeis University',s:'moodle',u:'https://moodle.brandeis.edu',a:'brandeis university'},
 {n:'Brandon University',s:'moodle',u:'https://moodle.brandonu.ca',a:'brandon university brandonu'},
 {n:'Brigham Young University',s:'canvas',u:'https://byu.instructure.com',a:'brigham young university byu'},
 {n:'Brock University',s:'brightspace',u:'https://lms.brocku.ca',a:'brock university brocku'},
 {n:'Brown University',s:'canvas',u:'https://canvas.brown.edu',a:'brown university'},
 {n:'California Institute of Technology',s:'canvas',u:'https://caltech.instructure.com',a:'california institute technology caltech'},
 {n:'California Polytechnic State University',s:'canvas',u:'https://canvas.calpoly.edu',a:'california polytechnic state university calpoly'},
 {n:'Cambrian College',s:'moodle',u:'https://moodle.cambriancollege.ca',a:'cambrian college sudbury cambriancollege'},
 {n:'Capilano University',s:'moodle',u:'https://elearn.capu.ca',a:'capilano university capilanou'},
 {n:'Carleton University',s:'brightspace',u:'https://brightspace.carleton.ca',a:'carleton university'},
 {n:'Carnegie Mellon University',s:'canvas',u:'https://canvas.cmu.edu',a:'carnegie mellon university cmu'},
 {n:'Case Western Reserve University',s:'canvas',u:'https://canvas.case.edu',a:'case western reserve university'},
 {n:'Cégep André-Laurendeau',s:'omnivox',u:'https://claurendeau.omnivox.ca',a:'claurendeau cegep andre laurendeau'},
 {n:'Cégep Beauce-Appalaches',s:'omnivox',u:'https://cegepba.omnivox.ca',a:'cegepba cegep beauce appalaches'},
 {n:'Cégep de Baie-Comeau',s:'omnivox',u:'https://cegep-baie-comeau.omnivox.ca',a:'cegep-baie-comeau cegep baie comeau baie-comeau'},
 {n:'Cégep de Bois-de-Boulogne',s:'omnivox',u:'https://bdeb.omnivox.ca',a:'bdeb bois-de-boulogne cegep bois boulogne'},
 {n:'Cégep de Chicoutimi',s:'omnivox',u:'https://cchic.omnivox.ca',a:'cegep chicoutimi cchic'},
 {n:'Cégep de Drummondville',s:'omnivox',u:'https://cegepdrummond.omnivox.ca',a:'cegepdrummond cegep drummondville'},
 {n:'Cégep de Granby Haute-Yamaska',s:'omnivox',u:'https://cegepgranby.omnivox.ca',a:'cegepgranby cegep granby haute yamaska'},
 {n:'Cégep de Jonquière',s:'moodle',u:'https://moodle.cegepjonquiere.ca',a:'cegepjonquiere cegep jonquiere'},
 {n:"Cégep de l'Abitibi-Témiscamingue",s:'omnivox',u:'https://cegepat.omnivox.ca',a:'cegepat cegep abitibi temiscamingue rouyn'},
 {n:"Cégep de l'Outaouais",s:'omnivox',u:'https://cegepoutaouais.omnivox.ca',a:'cegepoutaouais cegep outaouais gatineau hull'},
 {n:'Cégep de la Gaspésie et des Îles',s:'omnivox',u:'https://cegepgim.omnivox.ca',a:'cegepgim cegep gaspesie iles'},
 {n:'Cégep de Lévis',s:'omnivox',u:'https://cegeplevis.omnivox.ca',a:'cegeplevis cegep levis'},
 {n:'Cégep de Matane',s:'omnivox',u:'https://cegep-matane.omnivox.ca',a:'cegep-matane cegep matane'},
 {n:'Cégep de Rimouski',s:'omnivox',u:'https://cegep-rimouski.omnivox.ca',a:'cegep-rimouski cegep rimouski'},
 {n:'Cégep de Rivière-du-Loup',s:'omnivox',u:'https://cegeprdl.omnivox.ca',a:'cegeprdl cegep riviere loup riviere-du-loup'},
 {n:'Cégep de Rosemont',s:'omnivox',u:'https://crosemont.omnivox.ca',a:'cegep rosemont crosemont'},
 {n:'Cégep de Saint-Félicien',s:'moodle',u:'https://moodle.cegepstfe.ca',a:'stfe cegep saint felicien saint-felicien cegepstfe'},
 {n:'Cégep de Saint-Hyacinthe',s:'omnivox',u:'https://cegepsth.omnivox.ca',a:'cegepsth cegep saint hyacinthe saint-hyacinthe'},
 {n:'Cégep de Saint-Jérôme',s:'omnivox',u:'https://cstj.omnivox.ca',a:'cstj cegep saint jerome saint-jerome'},
 {n:'Cégep de Saint-Laurent',s:'omnivox',u:'https://cegep-st-laurent.omnivox.ca',a:'cegepsl cegep saint laurent cegep-st-laurent saint-laurent'},
 {n:'Cégep de Sainte-Foy',s:'omnivox',u:'https://csfoy.omnivox.ca',a:'csfoy cegep sainte foy cegep-ste-foy sainte-foy'},
 {n:'Cégep de Sept-Îles',s:'omnivox',u:'https://cegep-sept-iles.omnivox.ca',a:'cegep-sept-iles cegep sept iles sept-iles'},
 {n:'Cégep de Shawinigan',s:'omnivox',u:'https://cshawi.omnivox.ca',a:'cshawi cegep shawinigan'},
 {n:'Cégep de Sherbrooke',s:'omnivox',u:'https://cegepsherbrooke.omnivox.ca',a:'cegepsherbrooke cegep sherbrooke'},
 {n:'Cégep de Sorel-Tracy',s:'omnivox',u:'https://cegepst.omnivox.ca',a:'cegepst cegep sorel tracy sorel-tracy'},
 {n:'Cégep de Thetford',s:'omnivox',u:'https://cegepth.omnivox.ca',a:'cegepth cegep thetford'},
 {n:'Cégep de Trois-Rivières',s:'omnivox',u:'https://cegeptr.omnivox.ca',a:'cegeptr cegep trois rivieres trois-rivieres'},
 {n:'Cégep de Valleyfield',s:'omnivox',u:'https://colval.omnivox.ca',a:'colval cegep valleyfield'},
 {n:'Cégep de Victoriaville',s:'omnivox',u:'https://cegepvicto.omnivox.ca',a:'cgpvicto cegepvicto cegep victoriaville'},
 {n:'Cégep du Vieux Montréal',s:'omnivox',u:'https://cvm.omnivox.ca',a:'vieux montreal cvm cegep'},
 {n:'Cégep Édouard-Montpetit',s:'omnivox',u:'https://cegepmontpetit.omnivox.ca',a:'edouard-montpetit longueuil cegep edouard montpetit cegepmontpetit'},
 {n:'Cégep Garneau',s:'omnivox',u:'https://cegepgarneau.omnivox.ca',a:'francois-xavier-garneau cegep garneau cegepgarneau'},
 {n:'Cégep Heritage College',s:'omnivox',u:'https://cegep-heritage.omnivox.ca',a:'heritage cegep college cegep-heritage'},
 {n:'Cégep Limoilou',s:'omnivox',u:'https://climoilou.omnivox.ca',a:'limoilou quebec cegep climoilou'},
 {n:'Cégep Marie-Victorin',s:'omnivox',u:'https://collegemv.omnivox.ca',a:'collegemv cegep marie victorin marie-victorin'},
 {n:'Cégep Saint-Jean-sur-Richelieu',s:'omnivox',u:'https://cstjean.omnivox.ca',a:'cegep saint jean sur richelieu cstjean saint-jean'},
 {n:'Champlain College Lennoxville',s:'omnivox',u:'https://champlaincollege-lennoxville.omnivox.ca',a:'champlain lennoxville college champlaincollege-lennoxville'},
 {n:'Champlain College Saint-Lambert',s:'omnivox',u:'https://champlaincollege-st-lambert.omnivox.ca',a:'champlain saint-lambert college saint lambert champlaincollege-st-lambert'},
 {n:'Champlain College Saint-Lawrence',s:'omnivox',u:'https://champlaincollege-st-lawrence.omnivox.ca',a:'champlain saint-lawrence college saint lawrence slc champlaincollege-st-lawrence'},
 {n:'Clemson University',s:'canvas',u:'https://clemson.instructure.com',a:'clemson university'},
 {n:'Collège Ahuntsic',s:'omnivox',u:'https://collegeahuntsic.omnivox.ca',a:'ahuntsic college collegeahuntsic'},
 {n:'Collège André-Grasset',s:'omnivox',u:'https://grasset.omnivox.ca',a:'grasset college andre'},
 {n:'Collège Bart',s:'omnivox',u:'https://bart.omnivox.ca',a:'college bart'},
 {n:"Collège d'Alma",s:'moodle',u:'https://moodle.collegealma.ca',a:'alma college collegealma'},
 {n:'Collège de Maisonneuve',s:'omnivox',u:'https://cmaisonneuve.omnivox.ca',a:'cmaisonneuve college maisonneuve'},
 {n:'Collège de Montréal',s:'moodle',u:'https://cours.college-montreal.qc.ca',a:'cdm college montreal cours de'},
 {n:'Collège Ellis',s:'omnivox',u:'https://ellis.omnivox.ca',a:'college ellis trois-rivieres'},
 {n:'Collège Gérald-Godin',s:'omnivox',u:'https://cgodin.omnivox.ca',a:'cgodin college gerald godin gerald-godin'},
 {n:'Collège Inter-Dec',s:'omnivox',u:'https://interdec.omnivox.ca',a:'college inter dec interdec inter-dec'},
 {n:'Collège Jean-de-Brébeuf',s:'omnivox',u:'https://brebeuf.omnivox.ca',a:'brebeuf college jean'},
 {n:'Collège Laflèche',s:'omnivox',u:'https://clafleche.omnivox.ca',a:'college lafleche clafleche trois-rivieres'},
 {n:'Collège LaSalle',s:'omnivox',u:'https://collegelasalle.omnivox.ca',a:'lasalle college collegelasalle'},
 {n:'Collège Lionel-Groulx',s:'moodle',u:'https://clg.moodle.decclic.qc.ca',a:'clg college lionel groulx'},
 {n:'Collège Marianopolis',s:'omnivox',u:'https://marianopolis.omnivox.ca',a:'marianopolis college'},
 {n:'Collège Mathieu',s:'omnivox',u:'https://collegemathieu.omnivox.ca',a:'college mathieu collegemathieu gravalbourg'},
 {n:'Collège Mérici',s:'omnivox',u:'https://college-merici.omnivox.ca',a:'college merici college-merici'},
 {n:'Collège Montmorency',s:'moodle',u:'https://cmontmorency.moodle.decclic.qc.ca',a:'cmontmorency college montmorency'},
 {n:'College of New Caledonia',s:'brightspace',u:'https://brightspace.cnc.bc.ca',a:'college new caledonia nouvelle-caledonie prince george cnc'},
 {n:'College of the North Atlantic',s:'brightspace',u:'https://d2l.cna.nl.ca',a:'college north atlantic terre-neuve cna'},
 {n:'Collège Regina Assumpta',s:'moodle',u:'https://moodle.reginaassumpta.qc.ca',a:'cra college regina assumpta reginaassumpta'},
 {n:'Collège Sainte-Anne',s:'omnivox',u:'https://sainteanne.omnivox.ca',a:'sainte-anne college sainte anne sainteanne'},
 {n:'Collège Universel',s:'omnivox',u:'https://collegeuniversel.omnivox.ca',a:'college universel collegeuniversel gatineau'},
 {n:'Colorado State University',s:'canvas',u:'https://colostate.instructure.com',a:'colorado state university colostate'},
 {n:'Columbia University',s:'canvas',u:'https://courseworks2.columbia.edu',a:'columbia university courseworks2'},
 {n:'Cornell University',s:'canvas',u:'https://canvas.cornell.edu',a:'cornell university'},
 {n:'Creighton University',s:'canvas',u:'https://blueline.instructure.com',a:'creighton university blueline'},
 {n:'CY Cergy Paris Université',s:'moodle',u:'https://cours.cyu.fr',a:'cergy cyu cy paris universite cours'},
 {n:'Dartmouth College',s:'canvas',u:'https://canvas.dartmouth.edu',a:'dartmouth college'},
 {n:'Dawson College',s:'omnivox',u:'https://dawsoncollege.omnivox.ca',a:'dawson college dawsoncollege'},
 {n:'Drexel University',s:'canvas',u:'https://drexel.instructure.com',a:'drexel university'},
 {n:'Duke University',s:'canvas',u:'https://canvas.duke.edu',a:'duke university'},
 {n:'École de technologie supérieure',s:'moodle',u:'https://ena.etsmtl.ca',a:'ets genie ecole technologie superieure ena etsmtl'},
 {n:'École nationale de cirque',s:'omnivox',u:'https://ecolenationaledecirque.omnivox.ca',a:'ecole nationale cirque ecolenationaledecirque'},
 {n:'EM Lyon',s:'moodle',u:'https://learn.em-lyon.com',a:'emlyon em lyon learn'},
 {n:'ENS Paris',s:'moodle',u:'https://moodle.psl.eu',a:'ens paris'},
 {n:'First Nations University of Canada',s:'brightspace',u:'https://learn.fnuniv.ca',a:'first nations university canada learn premieres fnuniv'},
 {n:'Fleming College',s:'brightspace',u:'https://learn.flemingcollege.ca',a:'fleming college learn peterborough flemingcollege'},
 {n:'Florida International University',s:'canvas',u:'https://fiu.instructure.com',a:'florida international university fiu'},
 {n:'Florida State University',s:'canvas',u:'https://canvas.fsu.edu',a:'florida state university fsu'},
 {n:'George Brown College',s:'brightspace',u:'https://learn.georgebrown.ca',a:'george brown college learn toronto georgebrown'},
 {n:'George Mason University',s:'canvas',u:'https://canvas.gmu.edu',a:'george mason university gmu'},
 {n:'George Washington University',s:'canvas',u:'https://canvas.gwu.edu',a:'george washington university gwu'},
 {n:'Georgetown University',s:'canvas',u:'https://georgetown.instructure.com',a:'georgetown university'},
 {n:'Georgia Institute of Technology',s:'canvas',u:'https://gatech.instructure.com',a:'georgia institute technology gatech'},
 {n:'Grenoble École de Management',s:'moodle',u:'https://moodle.grenoble-em.com',a:'grenoble ecole management em'},
 {n:'Grenoble INP',s:'moodle',u:'https://moodle.grenoble-inp.fr',a:'grenoble inp'},
 {n:'Harvard University',s:'canvas',u:'https://canvas.harvard.edu',a:'harvard university'},
 {n:'HEC Montréal',s:'canvas',u:'https://hecmontreal.instructure.com',a:'hec zonecours gestion montreal'},
 {n:'Howard University',s:'canvas',u:'https://canvas.howard.edu',a:'howard university'},
 {n:'INALCO',s:'moodle',u:'https://moodle.inalco.fr',a:'inalco'},
 {n:'Indiana University Bloomington',s:'canvas',u:'https://iu.instructure.com',a:'indiana university bloomington'},
 {n:'INRS',s:'moodle',u:'https://moodle.inrs.ca',a:'recherche scientifique inrs'},
 {n:'INSA Lyon',s:'moodle',u:'https://moodle.insa-lyon.fr',a:'insa lyon'},
 {n:'INSA Rouen',s:'moodle',u:'https://moodle.insa-rouen.fr',a:'insa rouen'},
 {n:'INSA Strasbourg',s:'moodle',u:'https://moodle.insa-strasbourg.fr',a:'insa strasbourg'},
 {n:'INSA Toulouse',s:'moodle',u:'https://moodle.insa-toulouse.fr',a:'insa toulouse'},
 {n:"Institut de tourisme et d'hôtellerie du Québec",s:'moodle',u:'https://moodle.ithq.qc.ca',a:'ithq hotellerie tourisme institut quebec'},
 {n:'Institut Polytechnique de Paris',s:'moodle',u:'https://moodle.ip-paris.fr',a:'ip paris institut polytechnique'},
 {n:'Iowa State University',s:'canvas',u:'https://canvas.iastate.edu',a:'iowa state university iastate'},
 {n:'ISAE-SUPAERO',s:'moodle',u:'https://online.isae-supaero.fr',a:'isae supaero online'},
 {n:'John Abbott College',s:'omnivox',u:'https://johnabbott.omnivox.ca',a:'john abbott college johnabbott'},
 {n:'Kansas State University',s:'canvas',u:'https://k-state.instructure.com',a:'kansas state university k'},
 {n:'Lambton College',s:'brightspace',u:'https://d2l.lambtoncollege.ca',a:'lambton college sarnia lambtoncollege'},
 {n:'Laurentian University',s:'brightspace',u:'https://d2l.laurentian.ca',a:'laurentian university laurentienne sudbury'},
 {n:'Lethbridge Polytechnic',s:'canvas',u:'https://lethbridge.instructure.com',a:'lethbridge polytechnic'},
 {n:'Louisiana State University',s:'moodle',u:'https://moodle.lsu.edu',a:'louisiana state university lsu'},
 {n:'Manitoba Institute of Trades and Technology',s:'brightspace',u:'https://mylearning.mitt.ca',a:'manitoba institute trades technology mylearning mitt winnipeg'},
 {n:'Marquette University',s:'brightspace',u:'https://d2l.mu.edu',a:'marquette university'},
 {n:'Massachusetts Institute of Technology',s:'canvas',u:'https://canvas.mit.edu',a:'mit massachusetts institute technology'},
 {n:'McGill University',s:'brightspace',u:'https://mycourses2.mcgill.ca',a:'mcgill university mycourses2'},
 {n:'McMaster University',s:'brightspace',u:'https://avenue.cllmcmaster.ca',a:'mcmaster university avenue'},
 {n:'Memorial University of Newfoundland',s:'brightspace',u:'https://online.mun.ca',a:'memorial terre-neuve university newfoundland online mun'},
 {n:'Michigan State University',s:'brightspace',u:'https://d2l.msu.edu',a:'michigan state university msu'},
 {n:'Mohawk College',s:'canvas',u:'https://mycanvas.mohawkcollege.ca',a:'mohawk college mycanvas hamilton'},
 {n:'Mount Saint Vincent University',s:'moodle',u:'https://learn.msvu.ca',a:'mount saint vincent university learn msvu'},
 {n:'Nantes Université',s:'moodle',u:'https://madoc.univ-nantes.fr',a:'universite de nantes madoc univ-nantes'},
 {n:'NEOMA Business School',s:'moodle',u:'https://online.neoma-bs.fr',a:'neoma business school online bs'},
 {n:'New Brunswick Community College',s:'brightspace',u:'https://elearning.nbcc.ca',a:'new brunswick community college elearning nbcc'},
 {n:'New Jersey Institute of Technology',s:'canvas',u:'https://njit.instructure.com',a:'new jersey institute technology njit'},
 {n:'Niagara College',s:'brightspace',u:'https://brightspace.niagaracollege.ca',a:'niagara college niagaracollege'},
 {n:'North Carolina State University',s:'canvas',u:'https://ncsu.instructure.com',a:'north carolina state university ncsu'},
 {n:'North Island College',s:'brightspace',u:'https://mycourses.nic.bc.ca',a:'north island college mycourses nic'},
 {n:'Northeastern University',s:'canvas',u:'https://northeastern.instructure.com',a:'northeastern university'},
 {n:'Northern Alberta Institute of Technology',s:'brightspace',u:'https://lms.nait.ca',a:'northern alberta institute technology nait edmonton'},
 {n:'Northern Lights College',s:'brightspace',u:'https://d2l.nlc.bc.ca',a:'northern lights college nlc'},
 {n:'Northwestern University',s:'canvas',u:'https://canvas.northwestern.edu',a:'northwestern university'},
 {n:'Nova Scotia Community College',s:'brightspace',u:'https://nscconline.brightspace.com',a:'nova scotia community college nscconline nscc'},
 {n:'Ohio University',s:'canvas',u:'https://ohio.instructure.com',a:'ohio university'},
 {n:'Oklahoma State University',s:'canvas',u:'https://canvas.okstate.edu',a:'oklahoma state university okstate'},
 {n:'Oregon State University',s:'canvas',u:'https://canvas.oregonstate.edu',a:'oregon state university oregonstate'},
 {n:'Polytechnique Montréal',s:'moodle',u:'https://moodle.polymtl.ca',a:'poly polymtl genie polytechnique montreal'},
 {n:'Portland State University',s:'canvas',u:'https://learn.pdx.edu',a:'portland state university learn pdx'},
 {n:'Purdue University',s:'brightspace',u:'https://purdue.brightspace.com',a:'purdue university'},
 {n:"Queen's University",s:'brightspace',u:'https://onq.queensu.ca',a:'queens kingston queen university onq queensu'},
 {n:'Red River College Polytechnic',s:'brightspace',u:'https://learn.rrc.ca',a:'red river college polytechnic learn winnipeg rrc'},
 {n:'Rochester Institute of Technology',s:'brightspace',u:'https://mycourses.rit.edu',a:'rochester institute technology mycourses rit'},
 {n:'Royal Roads University',s:'moodle',u:'https://moodle.royalroads.ca/moodle',a:'royal roads university royalroads'},
 {n:'Saint Louis University',s:'canvas',u:'https://canvas.slu.edu',a:'saint louis university slu'},
 {n:"Saint Mary's University",s:'brightspace',u:'https://smu.brightspace.com',a:'saint mary university smu halifax'},
 {n:'San Diego State University',s:'canvas',u:'https://sdsu.instructure.com',a:'san diego state university sdsu'},
 {n:'San Francisco State University',s:'canvas',u:'https://sfsu.instructure.com',a:'san francisco state university sfsu'},
 {n:'San Jose State University',s:'canvas',u:'https://sjsu.instructure.com',a:'san jose state university sjsu'},
 {n:'Selkirk College',s:'moodle',u:'https://learn.selkirk.ca',a:'selkirk college learn nelson'},
 {n:'Séminaire de Sherbrooke',s:'omnivox',u:'https://seminaire-sherbrooke.omnivox.ca',a:'seminaire sherbrooke seminaire-sherbrooke'},
 {n:'Sheridan College',s:'brightspace',u:'https://slate.sheridancollege.ca',a:'sheridan college sheridancollege'},
 {n:'Simon Fraser University',s:'canvas',u:'https://canvas.sfu.ca',a:'sfu simon fraser university'},
 {n:'SKEMA Business School',s:'moodle',u:'https://moodle.skema.edu',a:'skema business school'},
 {n:'Southern Alberta Institute of Technology',s:'brightspace',u:'https://learn.sait.ca',a:'southern alberta institute technology learn sait calgary'},
 {n:'St. Francis Xavier University',s:'moodle',u:'https://moodle.stfx.ca',a:'st francis xavier university stfx'},
 {n:'St. Thomas University',s:'moodle',u:'https://moodle.stu.ca',a:'st thomas university saint-thomas stu'},
 {n:'Stanford University',s:'canvas',u:'https://canvas.stanford.edu',a:'stanford university'},
 {n:'Stony Brook University',s:'brightspace',u:'https://mycourses.stonybrook.edu',a:'stony brook university mycourses stonybrook'},
 {n:'TÉLUQ',s:'moodle',u:'https://ena.teluq.ca',a:'tele-universite teluq ena'},
 {n:'Texas A&M University',s:'canvas',u:'https://canvas.tamu.edu',a:'texas university tamu'},
 {n:'Texas Christian University',s:'brightspace',u:'https://d2l.tcu.edu',a:'texas christian university tcu'},
 {n:'Thompson Rivers University',s:'moodle',u:'https://moodle.tru.ca',a:'thompson rivers university tru kamloops'},
 {n:'Toulouse INP',s:'moodle',u:'https://moodle.inp-toulouse.fr',a:'toulouse inp'},
 {n:'Tufts University',s:'canvas',u:'https://canvas.tufts.edu',a:'tufts university'},
 {n:'Université Claude Bernard Lyon 1',s:'moodle',u:'https://moodle.univ-lyon1.fr',a:'universite claude bernard lyon univ lyon1'},
 {n:'Université Concordia',s:'moodle',u:'https://moodle.concordia.ca/moodle',a:'concordia universite'},
 {n:"Université d'Aix-Marseille",s:'moodle',u:'https://ametice.univ-amu.fr',a:'amu aix marseille universite ametice univ'},
 {n:"Université d'Angers",s:'moodle',u:'https://moodle.univ-angers.fr',a:'universite angers univ'},
 {n:"Université d'Artois",s:'moodle',u:'https://moodle.univ-artois.fr',a:'universite artois univ'},
 {n:"Université d'Orléans",s:'moodle',u:'https://celene.univ-orleans.fr',a:'universite orleans celene univ-orleans'},
 {n:'Université de Bordeaux',s:'moodle',u:'https://moodle.u-bordeaux.fr',a:'universite bordeaux u'},
 {n:'Université de Caen Normandie',s:'moodle',u:'https://ecampus-vert.unicaen.fr',a:'universite caen normandie ecampus unicaen'},
 {n:'Université de Guyane',s:'moodle',u:'https://cours.univ-guyane.fr',a:'universite guyane cours univ'},
 {n:"Université de l'Ontario français",s:'moodle',u:'https://moodle.uontario.ca',a:'universite ontario francais uof uontario'},
 {n:'Université de la Nouvelle-Calédonie',s:'moodle',u:'https://moodle.unc.nc',a:'universite nouvelle caledonie unc'},
 {n:'Université de La Réunion',s:'moodle',u:'https://moodle-central-2026.univ-reunion.fr',a:'universite reunion univ'},
 {n:'Université de Lille',s:'moodle',u:'https://moodle.univ-lille.fr',a:'universite lille univ'},
 {n:'Université de Mayotte',s:'moodle',u:'https://moodle.univ-mayotte.fr',a:'universite mayotte univ'},
 {n:'Université de Montpellier',s:'moodle',u:'https://moodle.umontpellier.fr',a:'universite montpellier umontpellier'},
 {n:'Université de Montréal',s:'moodle',u:'https://studium.umontreal.ca',a:'udem universite montreal studium umontreal'},
 {n:'Université de Perpignan',s:'moodle',u:'https://cours.univ-perp.fr',a:'universite perpignan cours univ perp'},
 {n:'Université de Poitiers',s:'moodle',u:'https://updago.univ-poitiers.fr',a:'universite poitiers updago univ-poitiers'},
 {n:'Université de Reims Champagne-Ardenne',s:'moodle',u:'https://cours.univ-reims.fr',a:'universite reims champagne ardenne cours univ'},
 {n:'Université de Rennes',s:'moodle',u:'https://foad.univ-rennes.fr',a:'universite rennes 1 rennes1 foad univ-rennes'},
 {n:'Université de Sherbrooke',s:'moodle',u:'https://moodle.usherbrooke.ca',a:'udes sherbrooke universite usherbrooke'},
 {n:'Université de Strasbourg',s:'moodle',u:'https://moodle.unistra.fr',a:'universite strasbourg unistra'},
 {n:'Université de Technologie de Belfort-Montbéliard',s:'moodle',u:'https://moodle.utbm.fr',a:'universite technologie belfort montbeliard utbm'},
 {n:'Université de Technologie de Compiègne',s:'moodle',u:'https://moodle.utc.fr',a:'universite technologie compiegne utc'},
 {n:'Université de Technologie de Troyes',s:'moodle',u:'https://moodle.utt.fr',a:'universite technologie troyes utt'},
 {n:'Université de Tours',s:'moodle',u:'https://celene.univ-tours.fr',a:'universite tours celene univ-tours'},
 {n:"Université du Littoral Côte d'Opale",s:'moodle',u:'https://moodle.univ-littoral.fr',a:'universite littoral cote opale univ'},
 {n:'Université Gustave Eiffel',s:'moodle',u:'https://elearning.univ-eiffel.fr',a:'eiffel universite gustave elearning univ'},
 {n:'Université Jean Moulin Lyon 3',s:'moodle',u:'https://moodle.univ-lyon3.fr',a:'universite jean moulin lyon univ lyon3'},
 {n:'Université Lumière Lyon 2',s:'moodle',u:'https://moodle.univ-lyon2.fr',a:'universite lumiere lyon univ lyon2'},
 {n:'Université Marie-et-Louis-Pasteur',s:'moodle',u:'https://moodle.univ-fcomte.fr',a:'universite marie louis pasteur univ fcomte besancon franche-comte'},
 {n:'Université Paris 8',s:'moodle',u:'https://moodle.univ-paris8.fr',a:'paris8 universite paris univ'},
 {n:'Université Paris Cité',s:'moodle',u:'https://moodle2026.u-pariscite.fr',a:'upcite universite paris cite u'},
 {n:'Université Paris-Saclay',s:'moodle',u:'https://ecampus.paris-saclay.fr',a:"ecampus paris saclay paris-sud paris sud universite paris 11 uvsq universite de versailles saint quentin en yvelines saint-quentin-en-yvelines universite evry paris-saclay universite d'evry universite d’evry ueve ens paris-saclay ens paris saclay agroparistech centralesupelec centrale supelec iogs institut d'optique institut d’optique graduate school supoptique"},
 {n:'Université Paul-Valéry Montpellier 3',s:'moodle',u:'https://moodle.univ-montp3.fr',a:'universite paul valery montpellier univ montp3'},
 {n:'Université Polytechnique Hauts-de-France',s:'moodle',u:'https://moodle.uphf.fr',a:'universite polytechnique hauts france uphf'},
 {n:'Université Rennes 2',s:'moodle',u:'https://cursus.univ-rennes2.fr',a:'universite rennes 2 rennes2 cursus univ-rennes2'},
 {n:'Université Rouen Normandie',s:'moodle',u:'https://universitice.univ-rouen.fr',a:'universite de rouen universitice univ-rouen'},
 {n:'Université Sainte-Anne',s:'moodle',u:'https://moodle.usainteanne.ca',a:"universite sainte anne sainte-anne pointe-de-l'eglise usainteanne"},
 {n:'Université Savoie Mont Blanc',s:'moodle',u:'https://moodle.univ-smb.fr',a:'universite savoie mont blanc univ smb'},
 {n:'Université Toulouse - Jean Jaurès',s:'moodle',u:'https://iris.univ-tlse2.fr',a:'universite toulouse jean jaures toulouse 2 toulouse ii le mirail ut2j iris univ-tlse2'},
 {n:'University at Albany',s:'brightspace',u:'https://brightspace.albany.edu',a:'university at albany'},
 {n:'University College of the North',s:'brightspace',u:'https://d2l.ucn.ca',a:'university college north nord the pas ucn'},
 {n:'University of Alberta',s:'canvas',u:'https://canvas.ualberta.ca',a:'university alberta ualberta edmonton uofa'},
 {n:'University of Arizona',s:'brightspace',u:'https://d2l.arizona.edu',a:'university arizona'},
 {n:'University of British Columbia',s:'canvas',u:'https://canvas.ubc.ca',a:'ubc university british columbia vancouver'},
 {n:'University of Calgary',s:'brightspace',u:'https://d2l.ucalgary.ca',a:'ucalgary university calgary'},
 {n:'University of California, Berkeley',s:'canvas',u:'https://learn.berkeley.edu',a:'uc berkeley university california learn'},
 {n:'University of California, Davis',s:'canvas',u:'https://canvas.ucdavis.edu',a:'university california davis ucdavis'},
 {n:'University of California, Riverside',s:'canvas',u:'https://elearn.ucr.edu',a:'university california riverside ucr'},
 {n:'University of California, San Diego',s:'canvas',u:'https://canvas.ucsd.edu',a:'university california san diego ucsd'},
 {n:'University of California, Santa Cruz',s:'canvas',u:'https://canvas.ucsc.edu',a:'university california santa cruz ucsc'},
 {n:'University of Central Florida',s:'canvas',u:'https://webcourses.ucf.edu',a:'university central florida webcourses ucf'},
 {n:'University of Chicago',s:'canvas',u:'https://canvas.uchicago.edu',a:'uchicago university chicago'},
 {n:'University of Colorado Boulder',s:'canvas',u:'https://canvas.colorado.edu',a:'university colorado boulder'},
 {n:'University of Denver',s:'canvas',u:'https://canvas.du.edu',a:'university denver'},
 {n:'University of Florida',s:'canvas',u:'https://ufl.instructure.com',a:'university florida ufl gainesville gatorlink'},
 {n:'University of Georgia',s:'brightspace',u:'https://uga.view.usg.edu',a:'university georgia elc'},
 {n:'University of Guelph',s:'brightspace',u:'https://courselink.uoguelph.ca',a:'guelph university courselink'},
 {n:'University of Houston',s:'canvas',u:'https://canvas.uh.edu',a:'university houston uh cougarnet'},
 {n:'University of Illinois Urbana-Champaign',s:'canvas',u:'https://canvas.illinois.edu',a:'university illinois urbana champaign'},
 {n:'University of Iowa',s:'canvas',u:'https://uiowa.instructure.com',a:'university iowa icon uiowa'},
 {n:'University of Kansas',s:'canvas',u:'https://canvas.ku.edu',a:'university kansas'},
 {n:'University of Lethbridge',s:'moodle',u:'https://moodle.uleth.ca',a:'university lethbridge uleth'},
 {n:'University of Maryland',s:'canvas',u:'https://umd.instructure.com',a:'university maryland elms umd'},
 {n:'University of Miami',s:'canvas',u:'https://miami.instructure.com',a:'university miami'},
 {n:'University of Michigan',s:'canvas',u:'https://umich.instructure.com',a:'umich university michigan'},
 {n:'University of Missouri',s:'canvas',u:'https://umsystem.instructure.com',a:'university missouri'},
 {n:'University of Nebraska-Lincoln',s:'canvas',u:'https://canvas.unl.edu',a:'university nebraska lincoln unl'},
 {n:'University of Nevada, Las Vegas',s:'canvas',u:'https://unlv.instructure.com',a:'university nevada las vegas unlv webcampus'},
 {n:'University of Nevada, Reno',s:'canvas',u:'https://webcampus.unr.edu',a:'university nevada reno unr'},
 {n:'University of New Hampshire',s:'canvas',u:'https://mycourses.unh.edu',a:'university new hampshire mycourses unh'},
 {n:'University of New Mexico',s:'canvas',u:'https://unm.instructure.com',a:'university new mexico learn unm'},
 {n:'University of North Carolina at Charlotte',s:'canvas',u:'https://uncc.instructure.com',a:'university north carolina at charlotte'},
 {n:'University of Northern British Columbia',s:'moodle',u:'https://moodle.unbc.ca',a:'university northern british columbia unbc'},
 {n:'University of Notre Dame',s:'canvas',u:'https://canvas.nd.edu',a:'university notre dame'},
 {n:'University of Oklahoma',s:'canvas',u:'https://canvas.ou.edu',a:'university oklahoma'},
 {n:'University of Oregon',s:'canvas',u:'https://canvas.uoregon.edu',a:'university oregon uoregon'},
 {n:'University of Ottawa',s:'brightspace',u:'https://uottawa.brightspace.com',a:'uottawa university ottawa'},
 {n:'University of Pennsylvania',s:'canvas',u:'https://canvas.upenn.edu',a:'upenn penn university pennsylvania'},
 {n:'University of Prince Edward Island',s:'moodle',u:'https://moodle31.upei.ca',a:'upei university prince edward island'},
 {n:'University of Regina',s:'moodle',u:'https://moodle.uregina.ca',a:'university regina uregina'},
 {n:'University of Rhode Island',s:'brightspace',u:'https://brightspace.uri.edu',a:'university rhode island uri'},
 {n:'University of Saskatchewan',s:'canvas',u:'https://canvas.usask.ca',a:'university saskatchewan usask saskatoon'},
 {n:'University of Southern California',s:'brightspace',u:'https://brightspace.usc.edu',a:'usc university southern california'},
 {n:'University of Tennessee',s:'canvas',u:'https://utk.instructure.com',a:'university tennessee utk'},
 {n:'University of Texas at Dallas',s:'canvas',u:'https://elearning.utdallas.edu',a:'university texas at dallas elearning utdallas'},
 {n:'University of the Fraser Valley',s:'brightspace',u:'https://brightspace.ufv.ca',a:'university fraser valley ufv'},
 {n:'University of Toronto',s:'canvas',u:'https://q.utoronto.ca',a:'uoft toronto university q utoronto'},
 {n:'University of Utah',s:'canvas',u:'https://utah.instructure.com',a:'university utah'},
 {n:'University of Vermont',s:'brightspace',u:'https://brightspace.uvm.edu',a:'university vermont uvm'},
 {n:'University of Victoria',s:'brightspace',u:'https://bright.uvic.ca',a:'university victoria uvic uviclearn'},
 {n:'University of Washington',s:'canvas',u:'https://canvas.uw.edu',a:'uw udub university washington'},
 {n:'University of Waterloo',s:'brightspace',u:'https://learn.uwaterloo.ca',a:'uwaterloo university waterloo learn'},
 {n:'University of Windsor',s:'brightspace',u:'https://brightspace.uwindsor.ca',a:'university windsor uwindsor'},
 {n:'University of Winnipeg',s:'brightspace',u:'https://nexus.uwinnipeg.ca',a:'university winnipeg nexus'},
 {n:'University of Wisconsin-Madison',s:'canvas',u:'https://canvas.wisc.edu',a:'university wisconsin madison wisc'},
 {n:'UQAC',s:'moodle',u:'https://moodle.uqac.ca',a:'chicoutimi saguenay uqac'},
 {n:'UQAM',s:'moodle',u:'https://ena01.uqam.ca',a:'uqam universite du quebec a montreal'},
 {n:'UQAT',s:'moodle',u:'https://moodle.uqat.ca',a:'abitibi temiscamingue rouyn uqat'},
 {n:'UQO',s:'moodle',u:'https://moodle.uqo.ca',a:'outaouais gatineau uqo'},
 {n:'UQTR',s:'moodle',u:'https://moodle.uqtr.ca',a:'trois-rivieres uqtr'},
 {n:'Vancouver Community College',s:'moodle',u:'https://moodle.vcc.ca',a:'vancouver community college vcc'},
 {n:'Vancouver Island University',s:'brightspace',u:'https://learn.viu.ca',a:'vancouver island university viu nanaimo'},
 {n:'Vanderbilt University',s:'brightspace',u:'https://brightspace.vanderbilt.edu',a:'vanderbilt university'},
 {n:'Vanier College',s:'omnivox',u:'https://vaniercollege.omnivox.ca',a:'vanier college vaniercollege'},
 {n:'Villanova University',s:'brightspace',u:'https://brightspace.villanova.edu',a:'villanova university'},
 {n:'Virginia Commonwealth University',s:'canvas',u:'https://virginiacommonwealth.instructure.com',a:'virginia commonwealth university vcu'},
 {n:'Wake Forest University',s:'canvas',u:'https://wakeforest.instructure.com',a:'wake forest university wfu'},
 {n:'Washington State University',s:'canvas',u:'https://wsu.instructure.com',a:'washington state university learn wsu'},
 {n:'Washington University in St. Louis',s:'canvas',u:'https://canvas.wustl.edu',a:'washington university in st louis wustl'},
 {n:'Wilfrid Laurier University',s:'brightspace',u:'https://d2l.wlu.ca',a:'wlu laurier wilfrid university'},
 {n:'Worcester Polytechnic Institute',s:'canvas',u:'https://canvas.wpi.edu',a:'worcester polytechnic institute wpi'},
 {n:'Yale University',s:'canvas',u:'https://yale.instructure.com',a:'yale university'}
];
function schoolKey(text){return String(text).normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase()}
for(const school of schools){school.k=schoolKey(school.n+' '+school.a)}
let visibleSchoolMatches=[];
const schoolHosts=new Map();
for(const school of schools){try{const host=new URL(school.u).hostname.toLowerCase().replace(/\.$/,'');const key=school.s+':'+host;if(!schoolHosts.has(key))schoolHosts.set(key,school.n)}catch{}}
function schoolMatches(value,service=''){
 const q=schoolKey(value).trim();if(q.length<2)return[];
 const scored=[];
 for(const school of schools){
  if(service&&school.s!==service)continue;
  const name=schoolKey(school.n),words=school.k.split(' ');
  const score=name.startsWith(q)?0:words.includes(q)?1:name.split(' ').some(word=>word.startsWith(q))?2:words.some(word=>word.startsWith(q))?3:school.k.includes(q)?4:9;
  if(score<9)scored.push([score,school]);
 }
 scored.sort((a,b)=>a[0]-b[0]||a[1].n.localeCompare(b[1].n,'fr'));
 return scored.slice(0,6).map(hit=>hit[1]);
}
function loginSchool(){
 const url=state.draft.url?.replace(/\/+$/,'');
 return url&&schools.find(s=>s.s===state.service&&s.u.replace(/\/+$/,'')===url);
}
function selectSchool(school){
 if(state.screen==='service'){
  if(state.busy||school&&school.s!==state.service)return;
  state.schoolIndex=-1;state.notice=null;
  if(!school){state.draft={customSite:true};render();$('f-url')?.focus();return}
  state.draft={url:school.u};render();
  $('browser-connect-form').querySelector('[type="submit"]').focus();
  return;
 }
 if(!school?.s){
  state.schoolIndex=-1;state.draft={};state.homePlatforms=true;state.homeMissing=true;
  render();document.querySelector('.home-platforms .tile')?.focus({preventScroll:true});
  return;
 }
 const account=!firstSetup.adding&&state.accounts.find(a=>a.service===school.s&&a.url.replace(/\/+$/,'')===school.u.replace(/\/+$/,''));
 const guided=tour.searching;
 openService(school.s,account?.id||'');
 if(!account){state.editing=true;state.draft.url=school.u}
 render();
 if(guided)openTuto($('settings-button'));
}
function selected(){return state.accounts.find(a=>a.service===state.service&&a.id===state.accountId)}
function messageLang(text){return t(text)===text?'en':language}
function notice(){return state.notice?.error?`<div class="notice error" role="alert" lang="${messageLang(state.notice.text)}">${esc(t(state.notice.text))}</div>`:''}
function esc(s){return String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))}
function icon(name){
 const paths={
  settings:'<circle cx="12" cy="12" r="3"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4m0-14.2-1.4 1.4M6.3 17.7l-1.4 1.4"/><circle cx="12" cy="12" r="8"/>',
  copy:'<rect x="8" y="8" width="13" height="13" rx="2"/><path d="M16 5V4a1 1 0 0 0-1-1H4a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h1"/>',
  check:'<path d="m5 12 4 4L19 6"/>',
  chevron:'<path d="m6 9 6 6 6-6"/>',
  back:'<use href="#icon-back"/>',
  info:'<circle cx="12" cy="12" r="8.5"/><path d="M12 10.5v6M12 7.5v.25"/>',
  refresh:'<path d="M19 8a8 8 0 1 0 1 7M19 3v5h-5"/>',
  pause:'<path d="M9 6v12M15 6v12"/>',
  alert:'<circle cx="12" cy="12" r="9"/><path d="M12 7.5v5M12 16v.2"/>',
  user:'<circle cx="12" cy="8" r="4"/><path d="M4.5 20a7.5 6 0 0 1 15 0"/>',
  pencil:'<path d="M4 16 16.3 3.7a2.1 2.1 0 0 1 3 0l1 1a2.1 2.1 0 0 1 0 3L8 20l-5 1zM14 6l4 4"/>',
  plus:'<path d="M5 12h14M12 5v14"/>',
  key:'<circle cx="15.5" cy="8.5" r="5.5"/><path d="m11.6 12.4-8.1 8.1M6 18l2 2M8.5 15.5l2 2"/>',
  logout:'<path d="M10 4H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h5M9 12h12m-5-5 5 5-5 5"/>',
  robot:'<path d="M12 7V4M1 12v4m22-4v4"/><circle cx="12" cy="3" r="1.25"/><rect x="3" y="7" width="18" height="14" rx="5"/><path d="M8 12v1.5m2 3q2 1.8 4 0"/><path class="robot-eye" d="M16 12v1.5"/>',
  search:'<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>',
  laptop:'<rect x="3" y="4.5" width="18" height="12" rx="2"/><path d="M2 19.5h20"/>',
  globe:'<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c3 3.3 3 13.7 0 17M12 3.5c-3 3.3-3 13.7 0 17"/>',
  down:'<path d="M12 5v14m-5.5-5.5L12 19l5.5-5.5"/>',
 };
 return `<svg viewBox="0 0 24 24" aria-hidden="true">${paths[name]||paths.back}</svg>`;
}
function normalizeUrl(value,service){const raw=(value||'').trim().replace(/\s+/g,'');if(!raw)return raw;const host=raw.replace(/^https?:\/\//i,'').split('/')[0];if(service==='omnivox')return 'https://'+(/omnivox\.ca$/i.test(host)?host:host.includes('.')?host:host+'.omnivox.ca');return 'https://'+raw.replace(/^https?:\/\//i,'').replace(/\/+$/,'')}
function findRows(matches){
 const service=state.screen==='service';
 const row=(index,id,content,extra='')=>`<button type="button" class="find-row${extra}" role="option" id="find-opt-${index}" aria-selected="${index===state.schoolIndex}" data-school="${id}" tabindex="-1">${content}</button>`;
 if(matches.length)return matches.map((school,index)=>{
  const name=`<span>${esc(school.n)}</span>`;
  if(service)return row(index,index,name);
  return row(index,index,`<img src="/assets/${school.s}.png" alt="">${name}<span class="find-service">${names[school.s]}</span>`);
 }).join('');
 return row(0,'custom',`<span class="find-custom-plus" aria-hidden="true">${icon('plus')}</span><span class="find-custom-label">${t('Other school')}</span>`,' find-row--custom');
}
function findField(school){
 const service=state.screen==='service';
 const query=service?school?.n||state.draft.loginQuery||'':state.draft.school||'';
 const label=t(service?'School':'Search your school');
 return `<div class="find">${icon('search')}<input id="school-find" name="${service?'loginQuery':'school'}" type="search" role="combobox" aria-haspopup="listbox" aria-expanded="false" aria-controls="find-list" aria-autocomplete="list" aria-label="${label}" placeholder="${t('Search your school')}" autocomplete="off" spellcheck="false" value="${esc(query)}" ${service&&state.busy?'disabled':''}><div class="find-list" id="find-list" role="listbox" aria-label="${label}" hidden></div></div>`;
}
// Mise à jour en place : re-rendre l'écran déplacerait le curseur au début du champ.
function renderFindList(){
 const input=$('school-find');if(!input)return;
 const service=state.screen==='service',query=input.value.trim(),list=$('find-list');
 const matches=schoolMatches(query,service?state.service:'');
 const open=query.length>=2&&(!service||!loginSchool())&&(!tour.searching||matches.length>0);
 visibleSchoolMatches=open?matches:[];
 list.hidden=!open;list.innerHTML=open?findRows(matches):'';
 input.setAttribute('aria-expanded',String(open));
 const active=list.querySelectorAll('[role="option"]')[state.schoolIndex];
 if(active){input.setAttribute('aria-activedescendant',active.id);active.scrollIntoView({block:'nearest'})}
 else input.removeAttribute('aria-activedescendant');
 updateCoachFace();
 if(tour.searching){
  const hint=searchHint(query,matches);
  if($('practice-text').textContent!==hint)$('practice-text').textContent=hint;
 }
}
function searchHint(query=(state.draft.school||'').trim(),matches=schoolMatches(query)){
 if(query.length<2)return tourText('Type the first few letters of your school’s name below.','Tape les premières lettres du nom de ton école ci-dessous.','Escribe las primeras letras del nombre de tu institución abajo.');
 return !matches.length
  ?tourText('No match. Try a shorter name.','Aucun résultat. Essaie un nom plus court.','Sin resultados. Prueba con un nombre más corto.')
  :tourText('Pick your school from the results and I’ll guide you through sign-in.','Choisis ton école dans les résultats. Je te guiderai pour la connexion.','Elige tu institución en los resultados y te guiaré para iniciar sesión.');
}
function updateCoachFace(){
 const face=document.querySelector('.coach-face img');
 if(!face)return;
 const searching=document.activeElement===$('school-find');
 const missing=searching&&$('school-find').value.trim().length>=2&&!document.querySelector('.find-row:not([data-school="custom"])');
 const expression=searching?(missing?'reflechi':'curieux'):face.dataset.rest;
 if(face.getAttribute('src')!==tutoFaces[expression])face.src=tutoFaces[expression];
}
document.addEventListener('focusin',e=>{if(e.target.id==='school-find')renderFindList()});
document.addEventListener('focusout',e=>{
 if(e.target.id!=='school-find'||e.target.closest('.find')?.contains(e.relatedTarget))return;
 e.target.setAttribute('aria-expanded','false');e.target.removeAttribute('aria-activedescendant');
 state.schoolIndex=-1;updateCoachFace();
});
function mapLines(){return `<svg class="map-lines" aria-hidden="true"><g class="map-paths"></g></svg>`}
function homeCoach(stage,paused){
 if(tour.searching)return `<div class="home-coach is-practice">
  <span class="coach-face"><img src="${tutoFaces.curieux}" data-rest="curieux" alt="" width="112" height="112"></span>
  <div class="coach-copy">
   <p class="coach-progress">${t('Tour with Milo')}</p>
   <h1 class="coach-title">${tourText('Your turn!','À toi de jouer !','¡Tu turno!')}</h1>
   <p class="coach-text" id="practice-text" role="status">${searchHint()}</p>
   <button class="icon-button coach-close" data-end-practice aria-label="${t('Close')}">×</button>
  </div>
 </div>`;
 const savedHidden=storage.get('student-mcp.coach-hidden'),hidden=savedHidden==='1'||savedHidden==='2'||savedHidden==='3';
 if(stage>1&&hidden)return `<h1 class="sr-only">${t('Student MCP')}</h1>`;
 const [face,title,text]=paused?['reflechi','Your services are paused','Open a service and turn on an account.']
  :stage===1?['sourire','Find your school','Enter its name to find your school.']
  :firstSetup.finished?['clin-doeil','You’re all set!','Manage your accounts and assistant access here.']
  :firstSetup.progress?['curieux','Almost there!','Resume where you left off when you’re ready.']
  :stage===2?['curieux','Choose your assistant','Open the guide for the web or an app on this computer.']
  :['clin-doeil','Your web link is ready','Copy it into the settings of a trusted assistant.'];
 const progress=stage===1?`${t('Step 1 of 3')}<span aria-hidden="true"><i></i><i></i><i></i></span>`:'';
 const close=stage>1?`<button class="icon-button coach-close" type="button" data-coach-dismiss="${stage}" aria-label="${t('Hide guide')}" title="${t('Hide guide')}">×</button>`:'';
 return `<div class="home-coach" data-step="${stage}">
  <span class="coach-face"><img src="${tutoFaces[face]}" data-rest="${face}" alt="" width="112" height="112"></span>
  <div class="coach-copy">
   <div class="coach-progress">${progress}
    <button class="coach-tour" data-tuto-open aria-haspopup="dialog"><svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="7"/><path d="M6.5 5 11 8l-4.5 3Z"/></svg>${t('Guided tour')}</button>
   </div>
   <h1 class="coach-title">${t(title)}</h1>
   <p class="coach-text">${t(text)}</p>${close}
  </div>
 </div>`;
}
function serviceTile(service){
 const accounts=state.accounts.filter(a=>a.service===service);
 const enabled=accounts.some(a=>a.enabled!==false);
 const status=enabled?'Active':accounts.length?'Paused':'Connect';
 const style=enabled?'connected':accounts.length?'connected service-off':'';
 return `<button class="tile ${style}" data-open="${service}" aria-label="${names[service]} ${accounts.length?'manage connection':'connect'}" aria-describedby="state-${service}">
  <img src="/assets/${service}.png" alt=""><span>${names[service]}</span>
  <span class="tile-status" id="state-${service}">${t(status)}</span>
 </button>`;
}
function publicLinkReady(){return state.public&&state.tunnel.startsWith('Ready(')&&/^https:\/\//.test(state.link)}
function homeLinkText(ready){
 if(ready)return state.link;
 if(!state.accounts.length)return t('Connect a service to create your link');
 const status=publicMessage();
 if(status==='Off')return t('Off · Only needed for web assistants');
 if(status==='Unavailable')return t(status);
 if(state.tunnel.startsWith('Reconnecting'))return t('Reconnecting your public link…');
 return t('Creating your public link…');
}
function homePlatforms(){
 return `<div class="home-platforms" id="home-platforms">
  <p class="home-platforms-hint">${t('Choose the platform for your school.')}</p>
  <div class="tiles">${serviceIds.map(serviceTile).join('')}</div>
 </div>`;
}
function home(){
 const ready=publicLinkReady(),active=state.accounts.some(a=>a.enabled!==false);
 const adding=state.screen==='add-school';
 const firstRun=!state.accounts.length&&!firstRunSkipped;
 const skippedDashboard=firstRunSkipped&&!state.accounts.length;
 const stage=active&&ready&&!firstSetup.progress?3:2;
 const tiles=serviceIds.map(serviceTile).join('');
 const content=firstRun||adding
  ? `${adding?pageNav('onboarding','Back'):''}${homeCoach(1,false)}${findField()}${state.homePlatforms?homePlatforms():''}${firstRun?`<footer class="setup-footer"><button type="button" data-skip-setup>${t('Set up later')}</button></footer>`:''}`
  : `${skippedDashboard?'':homeCoach(stage,!active)}${findField()}
  <div class="mind-map">${mapLines()}<div class="tiles">${tiles}</div>
   <div class="link-card">
    <button class="link-open" data-screen="links" aria-label="${t('Open link settings')}" aria-describedby="home-link-value">
     <span class="link-title">${t('Your public link')}</span>
     <span class="link-value" id="home-link-value">${esc(homeLinkText(ready))}</span>
    </button>${copyLinkButton('home',{disabled:!ready})}
   </div>
   <div class="ais"><button class="assistant-entry" data-assistant-choose>${icon('robot')}<span>${t(firstSetup.progress?'Resume setup':'Set up an assistant')}</span><span class="assistant-entry-arrow" aria-hidden="true">›</span></button></div>
  </div>`;
 return `<section class="home${firstRun||adding?' home-first-run':''}">${content}${notice()}</section>`;
}
let mindMapFrame=0;
function scheduleMindMap(){cancelAnimationFrame(mindMapFrame);mindMapFrame=requestAnimationFrame(drawMindMap)}
function drawMindMap(){
 const root=document.querySelector('.mind-map');if(!root)return;
 const box=root.getBoundingClientRect(),svg=root.querySelector('.map-lines');if(!box.width||!box.height)return;
 svg.setAttribute('viewBox',`0 0 ${box.width} ${box.height}`);
 const point=(element,side)=>{const r=element.getBoundingClientRect();return {x:r.left-box.left+(side==='left'?0:side==='right'?r.width:r.width/2),y:r.top-box.top+(side==='top'?0:side==='bottom'?r.height:r.height/2)}};
 const link=root.querySelector('.link-card'),linkBox=link.getBoundingClientRect(),compact=matchMedia('(max-width:44rem)').matches;
  const connections=[],tiles=[...root.querySelectorAll('.tile')],assistants=[...root.querySelectorAll('.assistant-entry')];
 const perSide=Math.ceil(tiles.length/2);
 tiles.forEach((tile,index)=>{
  const right=index<perSide,slot=right?index:index-perSide,total=right?perSide:tiles.length-perSide;
  const side=compact?'bottom':right?'right':'left',source=point(tile,side);
  const target=compact
   ?{x:linkBox.left-box.left+linkBox.width*(index+0.5)/tiles.length,y:linkBox.top-box.top}
   :{x:linkBox.left-box.left+(right?0:linkBox.width),y:linkBox.top-box.top+linkBox.height*(slot+0.5)/total};
   const branchStyle=tile.classList.contains('service-off')?'is-disabled':tile.classList.contains('connected')?'is-connected':'';
   connections.push({source,target,axis:compact?'y':'x',branchStyle});
 });
  assistants.forEach(assistant=>connections.push({source:point(link,'bottom'),target:point(assistant,'top'),axis:'y',assistant:true}));
 const paths=[];
   for(const {source,target,axis,assistant,branchStyle} of connections){
  let d;if(axis==='x'){const bend=(target.x-source.x)*.46;d=`M${source.x} ${source.y}C${source.x+bend} ${source.y} ${target.x-bend} ${target.y} ${target.x} ${target.y}`}else{const bend=(target.y-source.y)*.46;d=`M${source.x} ${source.y}C${source.x} ${source.y+bend} ${target.x} ${target.y-bend} ${target.x} ${target.y}`}
    paths.push(`<path class="map-branch${branchStyle?' '+branchStyle:''}" ${branchStyle==='is-disabled'?'pathLength="100" ':''}${assistant?'data-map-assistant ':''}d="${d}"/>`);
 }
 svg.querySelector('.map-paths').innerHTML=paths.join('');
}
const mindMapObserver='ResizeObserver' in window?new ResizeObserver(scheduleMindMap):null;
window.addEventListener('resize',scheduleMindMap,{passive:true});
function pageNav(backScreen,backLabel,tools=false){return `<div class="page-nav"><button class="back" data-screen="${backScreen}" aria-label="${t(backLabel)}" title="${t(backLabel)}">${icon('back')}</button>${tools?`<button class="back tools-entry" data-tools aria-label="${t('View tools')}" title="${t('View tools')}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h3v3H4zM11 6.5h9M4 11h3v3H4zM11 12.5h9M4 17h3v3H4zM11 18.5h9"/></svg><span>${t('View tools')}</span></button>`:''}</div>`}
function header(service,status,account){
 const [symbol,message]={
  signin:[null,'Connect your {service} account so your assistant can find your courses.'],
  edit:['key','Edit sign-in'],
  checking:['refresh','Checking connection…'],
  unchecked:['info','Connection not checked. Open the service again in a moment.'],
  connected:['check','Connected! Your assistant can use this account.'],
  paused:['pause','This account is paused. Turn it on to give your assistant access.'],
  failed:['alert','Connection failed'],
 }[status]??[];
 const target=status==='edit'?`${language==='fr'?' ':''}: <bdi class="profile-label">${esc(accountLabel(account))}</bdi>`:'';
 const lead=message?`<p class="service-lead is-${status}" id="service-status" role="status">${symbol?icon(symbol):''}<span>${t(message).replace('{service}',names[service])}${target}</span></p>`:'';
 return `<header class="service-head" data-service="${service}">
  ${pageNav('home','Back to services',true)}
  <div class="service-banner">
   <div class="service-identity"><span class="logo-frame"><img src="/assets/${service}.png" alt=""></span><h1>${names[service]}</h1></div>
   <img class="service-art" src="/assets/banner-${service}.webp" alt="" width="136" height="102">
   ${lead}
  </div>
 </header>`;
}
function accountHost(account){try{return new URL(account.url).host}catch{return account.url||names[state.service]}}
function accountSchool(account){let host='';try{host=new URL(account.url).hostname.toLowerCase().replace(/\.$/,'')}catch{}return host&&schoolHosts.get(account.service+':'+host)||''}
function accountPlace(account){return accountSchool(account)||accountHost(account)}
function accountLabel(account){return account.name||accountPlace(account)}
function connectionStatus(){
 if(checkingAccounts.has(`${state.service}:${state.accountId}`))return 'checking';
 if(!state.health)return 'unchecked';
 return state.health.error?'failed':'connected';
}
function accountStatus(account){return account.enabled===false?'paused':connectionStatus()}
function accountIdentity(a,active){
 const place=accountPlace(a),label=accountLabel(a);
 const avatar=`<span class="account-avatar" aria-hidden="true">${a.name?esc(Array.from(a.name)[0]):icon('user')}</span>`;
 if(active&&state.renaming)return `<form id="profile-name-form" class="account-row-select">${avatar}<input id="f-profile_name" class="inline-account-name profile-label" name="profile_name" aria-label="${t('Account name')}" maxlength="80" value="${esc(state.draft.profile_name??a.name??'')}" ${state.busy?'disabled':''} autocomplete="off"></form>`;
 const placeText=accountSchool(a)?esc(place):esc(place).replace(/\./g,'.<wbr>');
 return `<button type="button" class="account-row-select" data-account="${esc(a.id)}" aria-current="${active}" aria-label="${esc(label+(active?t(', selected'):''))}" ${active?`title="${t('Rename account')}" aria-describedby="service-status"`:''}>
  ${avatar}<span class="account-row-main">
   <span class="account-name"><span class="account-row-title">${a.name?esc(a.name):placeText}</span>${active?icon('pencil'):''}</span>
   ${a.name&&schoolKey(a.name)!==schoolKey(place)?`<span class="account-host profile-label">${placeText}</span>`:''}
  </span>
 </button>`;
}
function accountChoices(){
 const accounts=state.accounts.filter(a=>a.service===state.service);if(!accounts.length)return '';
 return `<div class="account-choices" role="list" aria-label="${t('Accounts')}">${accounts.map((a,index)=>{
  const active=a.id===state.accountId,on=a.enabled!==false;
  return `<div class="account-row ${active?'active is-'+accountStatus(a):''}" role="listitem">
   ${accountIdentity(a,active)}${active?accountActions(a):''}
   <label class="account-enabled">
    <span>${icon('robot')}${t('Assistant access')}</span>
    <input id="account-access-${index}" class="switch" type="checkbox" name="service_enabled" data-account-id="${esc(a.id)}" aria-label="${t('Assistant access')}: ${esc(accountLabel(a))}" ${on?'checked':''} ${state.busy?'disabled':''}>
   </label>
   ${active?accountHint():''}
  </div>`;
 }).join('')}</div>`;
}
function input(name,label,placeholder,type='text',value='',autofill='',help=''){value=state.draft[name]??value;const secret=type==='password';const open=!!state.help[name];
const helpBtn=help?`<button type="button" class="icon-button help" data-help="${name}" aria-label="${open?'Hide':'Show'} help for ${label}" aria-expanded="${open?'true':'false'}" aria-controls="help-${name}">⋯</button>`:'';
const eyeBtn=secret?`<button type="button" class="icon-button eye" data-eye="${name}" aria-label="${state.visible[name]?'Hide':'Show'} ${label}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6S2 12 2 12Z"/><circle cx="12" cy="12" r="2.5"/><path class="eye-slash" d="M4 4 20 20" ${state.visible[name]?'hidden':''}/></svg></button>`:'';
const helpPanel=help&&open?`<div class="help-panel" id="help-${name}" role="note">${help}</div>`:'';
return `<div class="field"><div class="field-head"><label for="f-${name}">${label}</label>${helpBtn}${eyeBtn}</div>${helpPanel}<input id="f-${name}" class="input" name="${name}" type="${secret&&state.visible[name]?'text':type==='url'?'text':type}" placeholder="${esc(placeholder)}" value="${esc(value)}" autocomplete="${autofill||'off'}" ${type==='url'?'inputmode="url"':''} ${name==='code'?'inputmode="numeric" maxlength="6"':name==='profile_name'?'maxlength="80"':''}></div>`}
function manualReady(values){
 if(!values.url?.trim())return false;
 return state.service==='brightspace'?!!values.token?.trim():!!values.username&&!!values.password;
}
function signInLink(action,label){
 return `<button type="button" class="signin-link" data-action="${action}" ${state.busy?'disabled':''}>${t(label)}</button>`;
}
function loginScreenContent(){
 const a=selected(),s=state.service;
 const examples={moodle:'https://studium.umontreal.ca',omnivox:'https://cegepxxx.omnivox.ca',brightspace:'https://mycourses2.mcgill.ca',canvas:'https://zonecours2.hec.ca',ecoledirecte:'https://www.ecoledirecte.com',pronote:'https://etab.index-education.net/pronote/'};
 const address=()=>input('url',s==='omnivox'?'Omnivox address':'Site address',examples[s],'url');
 if(!state.manualLogin){
  const school=loginSchool();
  const custom=state.draft.customSite||(state.draft.url&&!school);
  const picker=custom?address()+signInLink('school-search','Search by name')
   :`<div class="field"><div class="field-head"><label for="school-find">${t('School')}</label></div>${findField(school)}</div>`;
  return `<form id="browser-connect-form">
   ${picker}
   <p class="signin-help">${t('Your school’s site will open in your browser.')}</p>${notice()}
   <button class="full-button primary" type="submit" ${!state.draft.url?.trim()||state.busy?'disabled':''}>${t(state.busy?'Connecting…':'Sign in')}</button>
   ${['canvas','ecoledirecte','pronote'].includes(s)?'':signInLink('manual-login','Manual sign-in')}
  </form>`;
 }
 const credentials=s==='brightspace'
  ?input('token','Session cookie or access token','d2lSessionVal=…; d2lSecureSessionVal=…','password')
  :input('username',s==='omnivox'?'Student number':'Username',s==='omnivox'?'0000000':'firstname.lastname','text','','username')+
   input('password','Password',`${names[s]} password`,'password','','current-password');
 return `<form id="connect-form">${address()}${credentials}${notice()}
  <button type="submit" class="full-button primary" ${!manualReady(state.draft)||state.busy?'disabled':''}>${state.busy?'Connecting…':a?'Save changes':`Connect to ${names[s]}`}</button>
  ${signInLink('browser-login','Back to browser sign-in')}
 </form>`;
}
function accountHint(){
 if(connectionStatus()!=='failed')return '';
 return `<p class="hint" role="alert" lang="${messageLang(state.health.text)}">${esc(t(state.health.text))}</p>`;
}
function accountActions(a){
 const confirm=state.confirmDisconnect;
 const edit=a.manual_login===true?`<button class="secondary" data-action="edit">${icon('key')}${t('Edit sign-in')}</button>`:'';
 return `<div class="manage-actions" role="group" aria-label="${t('Actions for')} ${esc(accountLabel(a))}">
  ${confirm?`<button class="secondary" data-action="cancel-disconnect">${t('Cancel')}</button>`:edit}
  <button class="danger${confirm?' is-confirming':''}" data-action="disconnect">${icon('logout')}${t(confirm?'Confirm disconnection':'Disconnect')}</button>
 </div>`;
}
function manageScreenContent(){
 return `<div class="manage-card">
  ${accountChoices()}
  <button class="add-account" data-add>${icon('plus')}${t('Add account')}</button>
 </div>${notice()}`;
}
 function browserProgress(){const p=state.browserLogin?.progress;const labels={preparing:'Preparing the sign-in browser…',opening:'Opening the sign-in window…'};const text=t(labels[p?.phase]||'Finish signing in; this page will update automatically.');return esc(text)}
function serviceScreen(){
 const a=selected(),waiting=state.browserLogin?.state==='waiting'&&state.browserLogin.service===state.service;
 const show=(status,content)=>`${header(state.service,status,a)}<section class="form-screen">${content}</section>`;
 if(waiting)return show('waiting',`<p class="signin-progress" role="status">${icon('refresh')}${browserProgress()}</p><button class="full-button secondary" data-action="cancel">Cancel</button>`);
 if(state.verification)return show('verify',verifyScreenContent());
 if(a&&!state.editing)return show(accountStatus(a),manageScreenContent());
 return show(a?'edit':'signin',loginScreenContent());
}
function verifyScreenContent(){return `<h2>Identity verification</h2><p class="subtitle" data-server-text lang="${messageLang(state.verification)}">${esc(t(state.verification))}</p><form id="verify-form">${input('code','Security code (6 digits)','000000','text','','one-time-code')}${notice()}<button class="full-button primary" ${state.busy?'disabled':''}>${state.busy?'Verifying…':'Verify and connect'}</button></form><button class="full-button secondary" data-action="resend" ${state.busy?'disabled':''}>Send a new code</button><button class="full-button secondary" data-action="cancel" ${state.busy?'disabled':''}>Cancel verification</button>`}
function linkDetail(url){const cut=url.indexOf('/mcp/');return `<div class="link-detail" dir="ltr">${cut>0?`<span class="link-origin">${esc(url.slice(0,cut))}</span><wbr>${esc(url.slice(cut))}`:esc(url)}</div>`}
function localCard(){const live=state.local&&!!state.localLink;return live?`<div class="link-sheet-body" data-link-card="local" data-state="active">${linkDetail(state.localLink)}</div>`:''}
function publicCard(){const ready=publicLinkReady(),message=publicMessage();if(ready)return `<div class="link-sheet-body" data-link-card="public" data-state="active">${linkDetail(state.link)}</div>`;if(message==='Off')return '';return `<div class="link-sheet-body" data-link-card="public" data-state="${message==='Unavailable'?'unavailable':'waiting'}"><p class="link-status">${esc(t(message))}</p></div>`}
function linkSetting(name,label,tone,iconName,card,action){
 const id=`link-${name}`;
 return `<div class="link-setting link-setting--${tone}"><div class="link-setting-head"><span class="link-setting-icon" aria-hidden="true">${icon(iconName)}</span><label class="section-label" for="${id}">${t(label)}</label>${action}<input class="switch" id="${id}" type="checkbox" name="${name}" ${state[name]?'checked':''}></div>${card}</div>`;
}
function linkScreen(){return `
  <header class="links-heading"><button class="back" data-screen="home" aria-label="${t('Back to services')}" title="${t('Back to services')}">${icon('back')}</button><h1>${t('Your links')}</h1></header>
  <section class="link-settings" aria-label="${t('Your links')}">
   ${linkSetting('local','On this computer','mint','laptop',localCard(),state.local&&state.localLink?copyLinkButton('local'):'')}
   ${linkSetting('public','From the web','sky','globe',publicCard(),publicLinkReady()?copyLinkButton('public'):'')}
  </section>
  ${notice()}`}
function publicMessage(){
 if(!state.public||state.tunnel==='Stopped')return 'Off';
 if(publicLinkReady())return 'Active';
 if(state.tunnel.startsWith('Failed')||state.tunnel.startsWith('Ready('))return 'Unavailable';
 return state.tunnel==='Idle'&&!state.accounts.length?'Off':'Connecting…';
}
let updateState={},updateSubmitting=false,updateActionError='';
function renderUpdate(){
 const u=updateState,button=$('update-button'),status=$('update-status'),text=$('update-label');
 const showButton=!!(u.available||u.installing||u.ready);
 button.hidden=!showButton;text.hidden=false;
 text.textContent=u.current||'…';
 text.setAttribute('aria-label',(u.current?'Version '+u.current:'Checking version')+' · '+t('View what’s new'));text.title=t('View what’s new');
 const label=t('Install update')+(u.latest?' · '+u.latest:'');
 button.title=label;button.setAttribute('aria-label',label);
 button.disabled=updateSubmitting||!!u.installing||!!u.ready;
 button.setAttribute('aria-busy',String(updateSubmitting||!!u.installing));
 const message=updateActionError||u.install_error||(u.ready?t('Update ready. student-mcp will restart or open its installer.'):u.installing||updateSubmitting?t('Downloading update…'):'');
 status.hidden=!message;status.textContent=message?t(message):'';
}
function inlineChangelog(text){
 return esc(text)
  .replace(/`([^`]+)`/g,'<code>$1</code>')
  .replace(/\*\*([^*]+)\*\*/g,'<strong>$1</strong>')
  .replace(/\[([^\]]+)\]\((https:\/\/[^)\s]+)\)/g,'<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>');
}
function renderChangelog(markdown){
 const sections=[];
 for(const line of markdown.split('\n')){
  if(line.startsWith('## ')){sections.push({title:line.slice(3).trim(),items:[]});continue}
  const section=sections.at(-1);if(!section)continue;
  if(line.startsWith('- '))section.items.push(line.slice(2).trim());
  else if(line.trim()&&/^\s+/.test(line)&&section.items.length)section.items[section.items.length-1]+=' '+line.trim();
 }
 return sections.slice(0,4).map(section=>`<section class="changelog-section"><h3>${esc(section.title==='Unreleased'?t('Upcoming'):section.title)}</h3><ul>${section.items.map(item=>`<li>${inlineChangelog(item)}</li>`).join('')}</ul></section>`).join('');
}
const tutoFaces={sourire:'/assets/tuto/milo-sourire.webp','clin-doeil':'/assets/tuto/milo-clin-doeil.webp',curieux:'/assets/tuto/milo-curieux.webp',reflechi:'/assets/tuto/milo-reflechi.webp'};
function tutoContext(){
 if(state.screen==='onboarding')return firstSetup.progress.step==='local'?'local':'first-setup';
 if(state.screen==='links')return 'links';
 if(state.screen==='tools')return 'tools';
 if(state.screen==='assistant')return localAssistants.mode==='local'?'local':'assistant';
 if(state.screen==='service'){
  if(state.browserLogin?.state==='waiting'&&state.browserLogin.service===state.service)return 'wait';
  if(state.verification)return 'verify';
  if(selected()&&!state.editing)return 'manage';
  return state.manualLogin?'manual':'login';
 }
 return 'home';
}
function tourText(en,fr,es){return language==='fr'?fr:language==='es'?es:en}
// Keep each instruction beside its target and only offer steps present on this screen.
function tutoTips(context){
 const tips=[];
 const say=tourText;
 function step(selector,face,title,text,label='',action=null){
  const target=document.querySelector(selector);
  if(target?.getClientRects().length)tips.push({target,face,title,text,label,action});
 }
 // Hand off to the real control without clicking it, submitting a form or copying a secret.
 const use=selector=>()=>closeTuto(document.querySelector(selector));
 const address=()=>step('#f-url','curieux',say('Check the address','Vérifie l’adresse','Comprueba la dirección'),
  $('f-url')?.value?say(`Check that this is your school’s ${names[state.service]} address. If it looks right, go to the next step.`,
   `C’est bien l’adresse ${names[state.service]} de ton école ? Si oui, passe à la suite.`,
   `¿Es la dirección de ${names[state.service]} de tu institución? Si es así, sigue con el próximo paso.`)
  :say(`Paste the address you normally use to open ${names[state.service]}. The grey text is just an example.`,
   `Colle ici l’adresse que tu utilises pour ouvrir ${names[state.service]}. Le texte en gris est un exemple.`,
   `Pega la dirección que usas para abrir ${names[state.service]}. El texto gris es un ejemplo.`),
  say('Edit address','Modifier','Editar'),use('#f-url'));
 switch(context){
 case 'first-setup':{
  step('.setup-web-apps','sourire',t('Choose your assistant'),
   say('Pick the assistant you use in your browser. You’ll get a short video showing where to add your school link.',
    'Choisis l’assistant que tu utilises sur le web. Une courte vidéo te montrera où ajouter le lien.',
    'Elige el asistente que usas en el navegador. Un vídeo corto te mostrará dónde añadir el enlace.'));
  step('.setup-computer','curieux',t('On this computer'),
   say('For an installed app, see which ones were detected. You decide whether to configure one.',
    'Pour une appli installée, regarde celles qui ont été détectées. Tu choisis ensuite si tu veux en configurer une.',
    'Si usas una aplicación instalada, consulta las detectadas. Tú decides si quieres configurar una.'));
  step('.setup-guide .guide-capture','sourire',t('Guided tour'),
   say('Select the video to enlarge it, pause it or replay a step.',
    'Sélectionne la vidéo pour l’agrandir, la mettre en pause ou revoir une étape.',
    'Selecciona el vídeo para ampliarlo, pausarlo o repetir un paso.'));
  step('[data-copy=assistant]','reflechi',t('Copy link'),t('Paste the complete HTTPS link in the connector settings, not in a conversation. Keep student-mcp running.'));
  if(!publicLinkReady())step('.setup-guide-note','reflechi',t('Your public link'),setupLinkMessage());
  step('.setup-question','clin-doeil',t('Ask your first question'),
   say('Copy the question into your assistant. If it can see your courses, confirm here to finish.',
    'Colle la question dans ton assistant. S’il peut consulter tes cours, confirme ici pour terminer.',
    'Pega la pregunta en tu asistente. Si puede consultar tus cursos, confírmalo aquí para terminar.'));
  step('[data-setup="later"]','sourire',t('Set up later'),t('Resume where you left off when you’re ready.'));
  break;
 }
 case 'home':{
  step('.home>.find','sourire',t('Find your school'),
   say('Type at least two letters, then select your school. I’ll fill in its sign-in address for you.',
    'Tape au moins deux lettres, puis choisis ton école dans la liste. Je remplirai son adresse de connexion pour toi.',
    'Escribe al menos dos letras y elige tu institución. Rellenaré la dirección de inicio de sesión por ti.'),
   say('Try it','Essayer','Probar'),startGuidedSearch);
  const active=state.accounts.find(a=>a.enabled!==false);
  const service=(active||state.accounts[0])?.service||'moodle';
  const title=active?say('Your active service','Ton service actif','Tu servicio activo'):state.accounts.length?t('Paused'):say('School not listed?','École introuvable ?','¿No aparece tu institución?');
  const text=active?say(`Green means at least one ${names[service]} account is enabled. Open this tile to check its connection or pause access.`,
   `Le vert indique qu’au moins un compte ${names[service]} est actif. Ouvre cette tuile pour vérifier sa connexion ou suspendre l’accès.`,
   `El verde indica que hay una cuenta de ${names[service]} activa. Abre esta tarjeta para comprobar la conexión o pausar el acceso.`)
   :state.accounts.length?say('Open this grey tile and turn on an account to let your assistant use it again.',
    'Ouvre cette tuile grisée et réactive un compte pour que ton assistant puisse le consulter.',
    'Abre esta tarjeta gris y reactiva una cuenta para que tu asistente pueda consultarla.')
   :say('Choose your platform and search for your school. If it’s missing, you can enter its address. Try Moodle?',
    'Choisis ta plateforme et cherche ton école. Si elle manque, tu pourras saisir son adresse. On essaie avec Moodle ?',
    'Elige tu plataforma y busca tu institución. Si no aparece, puedes introducir su dirección. ¿Probamos con Moodle?');
  step(`.tile[data-open="${service}"]`,'curieux',title,text,
   state.accounts.length?'':say('Explore Moodle','Voir Moodle','Ver Moodle'),()=>visitFromHome('service'));
  step('.link-card','reflechi',t('Your public link'),
   publicLinkReady()?say('Copy this link only into a trusted assistant’s settings. Anyone with the link could access your school data.',
    'Copie ce lien uniquement dans les réglages d’un assistant de confiance. Toute personne qui le possède pourrait accéder à tes données scolaires.',
    'Copia este enlace solo en los ajustes de un asistente de confianza. Quien tenga el enlace podría acceder a tus datos académicos.')
   :say('Using an online assistant? Open this card to enable web access. You can skip this for an app on this computer.',
    'Tu utilises un assistant en ligne ? Ouvre cette carte pour activer l’accès web. Pour une appli sur cet ordinateur, tu peux passer cette étape.',
    '¿Usas un asistente en línea? Abre esta tarjeta para activar el acceso web. Para una aplicación en este ordenador, puedes saltarte este paso.'),
   say('Explore links','Voir les liens','Ver enlaces'),()=>visitFromHome('links'));
  step('.assistant-entry','clin-doeil',t('Choose your assistant'),
   say('This button opens the video guides and the list of apps on your computer. Let’s see where to start.',
    'Ce bouton ouvre les guides vidéo et la liste des applis de ton ordinateur. Je te montre par où commencer ?',
    'Este botón abre las guías en vídeo y la lista de aplicaciones de tu ordenador. ¿Te enseño por dónde empezar?'),
   say('Show me','Montre-moi','Muéstrame'),()=>visitFromHome('assistant'));
  break;
 }
 case 'links':
  step('.link-setting:first-child .section-label','sourire',t('On this computer'),
   say('For an app running here, use the local link if it asks for one. It works only on this computer.',
    'Si une appli installée ici te demande une adresse, utilise le lien local. Il fonctionne uniquement sur cet ordinateur.',
    'Si una aplicación instalada aquí te pide una dirección, usa el enlace local. Solo funciona en este ordenador.'));
  step('.link-setting:last-child .section-label','curieux',t('From the web'),
   say('Turn this on for an online assistant. Turn it off again to cut off web access. This tour never changes the switch.',
    'Active cet interrupteur pour un assistant en ligne. Désactive-le pour couper l’accès web. La visite ne change aucun réglage.',
    'Activa este interruptor para un asistente en línea. Desactívalo para cortar el acceso web. La visita no cambia los ajustes.'));
  step(publicLinkReady()?'[data-copy="public"]':'.link-setting--sky','reflechi',t('Your public link'),
   publicLinkReady()?say('Paste the link into the connector settings, never into a chat. Keep it private like a password.',
    'Colle le lien dans les réglages du connecteur, jamais dans la conversation. Garde-le secret comme un mot de passe.',
    'Pega el enlace en los ajustes del conector, nunca en el chat. Guárdalo como una contraseña.')
   :say('When web access is active, Copy appears here. Keep the link private and paste it only in the connector settings.',
    'Quand l’accès web est prêt, le bouton Copier apparaît ici. Garde le lien secret et colle-le uniquement dans les réglages du connecteur.',
    'Cuando el acceso web esté listo, aparecerá Copiar. Mantén el enlace en privado y pégalo solo en los ajustes del conector.'));
  break;
 case 'login':
  step('#browser-connect-form .find','curieux',t('Pick your school'),
   say('Check the school name or type at least two letters to search. If your school isn’t listed, choose the last option to enter its address.',
    'Vérifie le nom ou tape au moins deux lettres pour chercher ton établissement. S’il manque, choisis la dernière option pour saisir son adresse.',
    'Comprueba el nombre o escribe al menos dos letras para buscar tu institución. Si no aparece, elige la última opción para introducir su dirección.'),
   t('Search your school'),use('#school-find'));
  address();
  step('#browser-connect-form [type="submit"]','sourire',t('Sign in'),
   say('This opens a private window. Sign in on your school’s site, then come back here to check the account.',
    'Ce bouton ouvre une fenêtre privée. Connecte-toi sur le site de ton école, puis reviens ici pour vérifier ton compte.',
    'Este botón abre una ventana privada. Inicia sesión en el sitio de tu institución y vuelve aquí para comprobar tu cuenta.'),
   say('My turn','À moi de jouer','Mi turno'),use('#browser-connect-form [type="submit"]'));
  step('[data-action="manual-login"]','reflechi',t('Manual sign-in'),
   say('Use this only if the browser method fails. Enter your details in this app, never in the assistant chat.',
    'Utilise cette option si le navigateur ne fonctionne pas. Saisis tes identifiants ici, jamais dans la conversation avec ton assistant.',
    'Usa esta opción si falla el navegador. Introduce tus datos aquí, nunca en el chat del asistente.'));
  break;
 case 'manual':
  address();
  step('#f-username, #f-token','reflechi',t('Manual sign-in'),
   say('Use the details from your school. Never send your password, cookie or token to an assistant.',
    'Utilise les informations de ton école. Ne transmets jamais ton mot de passe, ton cookie ou ton jeton à un assistant.',
    'Usa los datos de tu institución. Nunca envíes tu contraseña, cookie o token a un asistente.'));
  step('#connect-form .primary','clin-doeil',t('Connect'),
   say('Complete the fields above to unlock this button. If your school asks for a code, enter it on the next screen.',
    'Remplis les champs pour activer ce bouton. Si ton école demande un code, saisis-le à l’écran suivant.',
    'Completa los campos para activar este botón. Si tu institución pide un código, introdúcelo en la siguiente pantalla.'));
  break;
 case 'manage':
  step('.account-row.active .account-row-select','sourire',t('Your account'),
   say('Select an account to manage it. Select its name again to give it a nickname, like “Campus”. Disconnect applies to the selected account; Edit sign-in appears only for manual sign-in.',
    'Sélectionne un compte pour le gérer. Clique de nouveau sur son nom pour lui donner un surnom, par exemple « Campus ». Déconnecter s’applique au compte sélectionné ; Modifier les identifiants apparaît uniquement pour la connexion manuelle.',
    'Selecciona una cuenta para gestionarla. Pulsa de nuevo su nombre para darle un apodo, como «Campus». Desconectar se aplica a la cuenta seleccionada; Cambiar credenciales aparece solo para el inicio de sesión manual.'));
  step('.account-row.active .switch','reflechi',t('Available to assistants'),
   selected()?.enabled===false?say('This account is paused. Turn this switch back on to let your assistant use it again.',
    'Ce compte est en pause. Réactive cet interrupteur pour que ton assistant puisse le consulter de nouveau.',
    'Esta cuenta está en pausa. Reactiva el interruptor para que tu asistente pueda consultarla de nuevo.')
   :say('Switch this account off to pause access without removing it. Switch it back on when you need it.',
    'Désactive cet interrupteur pour suspendre l’accès à ce compte sans le supprimer. Réactive-le quand tu en as besoin.',
    'Apaga este interruptor para pausar el acceso a la cuenta sin eliminarla. Reactívalo cuando lo necesites.'));
  step('[data-add]','clin-doeil',t('Add account'),
   say('Studying at two schools? Add a second account here. Your first one stays in the list.',
    'Tu étudies dans deux écoles ? Ajoute un deuxième compte ici. Le premier reste dans la liste.',
    '¿Estudias en dos centros? Añade otra cuenta aquí. La primera seguirá en la lista.'));
  break;
 case 'assistant':
  step('.assistant-modes','sourire',say('Web or app?','Web ou appli ?','¿Web o aplicación?'),
   say('Stay on Web if you use a browser. For an installed app, choose On this computer to see which apps were detected.',
    'Reste sur Web si tu utilises un navigateur. Pour une appli installée, choisis « Sur cet ordinateur » pour voir les applis détectées.',
    'Quédate en Web si usas un navegador. Para una aplicación instalada, elige «En este ordenador» para ver las aplicaciones detectadas.'));
  step('.assistant-switcher','curieux',t('Choose your assistant'),
   say('Choose an icon to change the video. Each assistant has different connector settings.',
    'Choisis une icône pour changer de vidéo. Chaque assistant a ses propres réglages de connexion.',
    'Elige un icono para cambiar de vídeo. Cada asistente tiene sus propios ajustes de conexión.'));
  step('.guide-link','reflechi',t('Open the connector settings'),
   publicLinkReady()?say('This opens the assistant in a new tab. Add student-mcp as a connector and paste your public link into its URL field.',
    'Ce bouton ouvre ton assistant dans un autre onglet. Ajoute le connecteur student-mcp et colle ton lien public dans le champ URL.',
    'Este botón abre tu asistente en otra pestaña. Añade el conector student-mcp y pega tu enlace público en el campo URL.')
   :say('First, enable web access from the link card on the home screen. Then come back here to open your assistant’s settings.',
    'Active d’abord l’accès web dans la carte du lien sur l’accueil. Reviens ensuite ici pour ouvrir les réglages de ton assistant.',
    'Primero activa el acceso web en la tarjeta del enlace de la pantalla inicial. Luego vuelve aquí para abrir los ajustes del asistente.'));
  step('.video-steps','clin-doeil',t('Ask your first question'),
   say('Use the arrows to replay a step. Once connected, try asking: “What assignments are due this week?”',
    'Utilise les flèches pour revoir une étape. Une fois la connexion faite, demande : « Quels devoirs dois-je rendre cette semaine ? »',
    'Usa las flechas para repetir un paso. Cuando te conectes, pregunta: «¿Qué tareas debo entregar esta semana?»'));
  break;
 case 'local':
  step('[data-assistant-scan]','sourire',t('Scan again'),
   say('Just installed an app? Scan again to refresh the list. Scanning does not change any settings.',
    'Tu viens d’installer une appli ? Relance la détection pour actualiser la liste. La recherche ne modifie aucun réglage.',
    '¿Acabas de instalar una aplicación? Repite la búsqueda para actualizar la lista sin cambiar los ajustes.'));
  step(localAssistants.selected?'.local-app-item.is-selected':'.local-app-list:not(.is-muted) .local-app-item:first-child','curieux',t('Detected apps'),
   say('Select an app, then confirm setup to add student-mcp. An app marked Configured is already set up.',
    'Sélectionne une appli, puis confirme la configuration pour ajouter student-mcp. La mention « Configuré » indique que c’est déjà fait.',
    'Elige una aplicación y confirma la configuración para añadir student-mcp. Si pone «Configurado», ya está lista.'));
  step('.other-apps summary','reflechi',t('Not detected apps'),
   say('Expand this list to see supported apps that weren’t found. Install your app first, then scan again.',
    'Déplie cette liste pour voir les applis compatibles non détectées. Installe ton appli, puis relance la détection.',
    'Abre la lista de aplicaciones compatibles no detectadas. Instala la tuya y repite la búsqueda.'));
  break;
 case 'tools':
  step('.tools-heading h1','sourire',t('What are tools?'),
   say('These are actions your assistant can perform. Ask in your own words, for example “List my courses”.',
    'Ce sont les actions que ton assistant peut effectuer. Demande-lui simplement, par exemple : « Montre-moi mes cours. »',
    'Son acciones que puede realizar tu asistente. Pídeselas con tus palabras, por ejemplo: «Muéstrame mis cursos».'));
  step('.tool-card:first-child','curieux',say('Read a tool card','Lis une fiche','Lee una ficha'),
   say('The description explains what this tool does. You don’t have to memorize its name or type it into the chat.',
    'La description explique ce que fait cet outil. Tu n’as pas besoin de retenir son nom ni de le taper dans la conversation.',
    'La descripción explica qué hace la herramienta. No necesitas memorizar su nombre ni escribirlo en el chat.'));
  break;
 case 'wait':
  step('.form-screen [role="status"]','reflechi',t('Sign in'),
   say('Finish signing in in the other window. I’ll update this page automatically when your account is connected.',
    'Termine la connexion dans l’autre fenêtre. Cette page se mettra à jour dès que ton compte sera connecté.',
    'Termina de iniciar sesión en la otra ventana. Esta página se actualizará cuando se conecte tu cuenta.'));
  step('[data-action="cancel"]','sourire',t('Cancel'),
   say('Wrong school? Cancel here and choose another school.',
    'Ce n’est pas la bonne école ? Annule ici et choisis un autre établissement.',
    '¿No es tu institución? Cancela aquí y elige otra.'));
  break;
 case 'verify':
  step('#f-code','reflechi',t('Security code'),
   say('Enter the six digits from your school here. Never share this code with your assistant.',
    'Saisis ici les six chiffres envoyés par ton école. Ne partage jamais ce code avec ton assistant.',
    'Introduce aquí los seis dígitos enviados por tu institución. Nunca compartas el código con tu asistente.'),
   say('Enter code','Saisir le code','Escribir código'),use('#f-code'));
  step('[data-action="resend"]','curieux',t('Still not received?'),
   say('Request a new code here, then use the most recent one.',
    'Demande un nouveau code ici, puis utilise le plus récent.',
    'Pide aquí un código nuevo y usa el más reciente.'));
  break;
 }
 return tips;
}
const tour={index:0,context:'',parent:null,tip:null,trigger:null,frame:0,video:null,searching:false};
const tourDialog=$('tuto-dialog');
function startGuidedSearch(){
 closeTuto();
 tour.searching=true;
 render();
 $('school-find').focus();
 renderFindList();
}
function endGuidedSearch(){
 tour.searching=false;
 render();
 $('school-find').focus({preventScroll:true});
}
function positionTuto(){
 if(!tourDialog.open||!tour.tip?.target.isConnected)return;
 const {target}=tour.tip,spot=$('tuto-spot'),bubble=$('tuto-bubble'),panel=$('tuto-panel');
 const w=tourDialog.clientWidth,h=tourDialog.clientHeight,edge=12,gap=20,pad=5;
 const clamp=(n,min,max)=>Math.max(min,Math.min(max,n));
 // Scroll the actual page, never duplicate a field, password or link inside the tutorial.
 let r=target.getBoundingClientRect();
 const short=matchMedia('(max-height:32rem)').matches;
 const topBar=short?edge+pad:document.querySelector('.global-bar').getBoundingClientRect().bottom+10;
 if(r.top<topBar-1||r.bottom>h-edge){
  target.scrollIntoView({block:'center',behavior:'instant'});
  r=target.getBoundingClientRect();
 }
 panel.style.maxHeight='';
 const bw=bubble.offsetWidth,bh=bubble.offsetHeight;
 const above=r.top-pad-gap-edge,below=h-r.bottom-pad-gap-edge;
 const left=r.left-pad-gap-edge,right=w-r.right-pad-gap-edge;
 let side=below>=bh?'bottom':above>=bh?'top':right>=bw?'right':left>=bw?'left':below>=above?'bottom':'top';
 const vertical=side==='bottom'||side==='top';
 if(vertical&&Math.max(above,below)<bh){
  // On short screens, make room for the instructions before making them scroll.
  const desired=short||side==='bottom'?topBar:h-edge-pad-r.height;
  window.scrollBy({top:r.top-desired,behavior:'instant'});
  r=target.getBoundingClientRect();
  side=r.top>h-r.bottom?'top':'bottom';
  const room=Math.max(r.top,h-r.bottom)-pad-gap-edge;
  panel.style.maxHeight=`${Math.max(96,room)}px`;
 }
 const height=bubble.offsetHeight,cx=r.left+r.width/2,cy=r.top+r.height/2;
 const x=vertical?clamp(cx-bw/2,edge,w-edge-bw):side==='left'?r.left-pad-gap-bw:r.right+pad+gap;
 const y=vertical?(side==='top'?r.top-pad-gap-height:r.bottom+pad+gap):cy-height/2;
 const top=clamp(y,edge,h-edge-height);
 Object.assign(spot.style,{left:`${r.left-pad}px`,top:`${r.top-pad}px`,width:`${r.width+2*pad}px`,height:`${r.height+2*pad}px`,
  borderRadius:`${clamp(parseFloat(getComputedStyle(target).borderTopLeftRadius)+pad,12,r.height/2+pad)}px`});
 bubble.dataset.side=side;
 bubble.style.left=`${x}px`;bubble.style.top=`${top}px`;
 bubble.style.setProperty('--pointer',`${vertical?clamp(cx-x,24,bw-24):clamp(cy-top,24,height-24)}px`);
}
function scheduleTuto(){
 if(!tourDialog.open)return;
 cancelAnimationFrame(tour.frame);tour.frame=requestAnimationFrame(positionTuto);
}
function renderTuto(){
 const context=tutoContext(),steps=tutoTips(context);
 if(!steps.length){closeTuto();return}
 const changed=tour.context!==context;
 if(changed){tour.context=context;tour.index=0}
 tour.index=Math.min(tour.index,steps.length-1);
 const tip=steps[tour.index],previous=tour.tip;
 tour.tip=tip;
 const video=document.querySelector('video[data-guide-video]');
 if(video){
  if(!video.paused||video.autoplay)tour.video=video;
  video.autoplay=false;video.pause();
 }
 const last=tour.index===steps.length-1;
 $('tuto-prev').disabled=tour.index===0&&tour.parent===null;
 $('tuto-next').textContent=t(last?(tour.parent!==null&&context!=='assistant'?'Continue':'Done'):'Next');
 $('tuto-try').hidden=!tip.label;
 $('tuto-try').textContent=tip.label;
 $('tuto-spot').classList.toggle('can-try',!!tip.label);
 const count=`${tour.index+1} / ${steps.length}`;
 if(!previous||previous.title!==tip.title||previous.text!==tip.text||$('tuto-count').textContent!==count){
  const face=$('tuto-face');face.src=tutoFaces[tip.face];
  $('tuto-title').textContent=tip.title;$('tuto-text').textContent=tip.text;
  $('tuto-count').textContent=count;
  $('tuto-track').innerHTML=steps.map((_,i)=>`<i${i<=tour.index?' class="filled"':''}></i>`).join('');
  $('tuto-panel').scrollTop=0;
  if(!matchMedia('(prefers-reduced-motion: reduce)').matches)
   face.animate([{transform:'rotate(-9deg) scale(.85)'},{transform:'rotate(4deg) scale(1.05)'},{transform:'none'}],{duration:280,easing:'ease-out'});
 }
 positionTuto();
 if(changed||!tourDialog.contains(document.activeElement)||document.activeElement.disabled||document.activeElement.hidden)$('tuto-next').focus({preventScroll:true});
}
function openTuto(trigger){
 if(tourDialog.open)return;
 if(tour.searching)endGuidedSearch();
 tour.trigger=trigger.closest('#settings-menu')?$('settings-button'):trigger;
 tour.scroll=window.scrollY;
 tour.context='';tour.parent=null;tour.tip=null;
 tourDialog.showModal();
 renderTuto();
}
// Only these navigation choices can change screens. Advancing never clicks a highlighted control.
function visitFromHome(screen){
 if(state.screen!=='home')return;
 tour.parent={index:tour.index,draft:state.draft,schoolIndex:state.schoolIndex};
 if(screen==='service'&&!state.accounts.length)openService('moodle','');
 else if(screen==='links'){state.screen='links';render()}
 else if(screen==='assistant')openAssistant('chatgpt');
}
function resumeHomeTour(advance){
 const {index,draft,schoolIndex}=tour.parent;
 tour.parent=null;tour.context='home';tour.index=index+Number(advance);
 Object.assign(state,{screen:'home',draft,schoolIndex});
 render();
}
function moveTuto(direction){
 const index=tour.index+direction;
 if(index<0){if(tour.parent)resumeHomeTour(false);return}
 if(index>=tutoTips(tour.context).length){
  if(tour.parent&&tour.context!=='assistant')resumeHomeTour(true);
  else closeTuto();
  return;
 }
 tour.index=index;renderTuto();
}
function closeTuto(focus){
 if(!tourDialog.open)return;
 tourDialog.close();
 cancelAnimationFrame(tour.frame);
 const returnTo=tour.trigger?.getClientRects().length?tour.trigger:$('settings-button');
 if(focus){
  focus.scrollIntoView({block:'center',behavior:'instant'});focus.focus({preventScroll:true});
 }else{
  window.scrollTo(0,tour.parent?0:tour.scroll);
  returnTo.focus({preventScroll:true});
 }
 if(tour.video?.isConnected&&!matchMedia('(prefers-reduced-motion: reduce)').matches)tour.video.play().catch(()=>{});
 tour.tip=null;tour.video=null;tour.trigger=null;tour.parent=null;
}
$('tuto-prev').addEventListener('click',()=>moveTuto(-1));
$('tuto-next').addEventListener('click',()=>moveTuto(1));
tourDialog.addEventListener('cancel',e=>{e.preventDefault();closeTuto()});
tourDialog.addEventListener('keydown',e=>{
 if(e.key==='ArrowRight'||e.key==='ArrowLeft'){e.preventDefault();moveTuto(e.key==='ArrowRight'?1:-1)}
});
tourDialog.addEventListener('click',e=>{
 if(e.target===tourDialog||e.target.closest('[data-tuto-close]'))closeTuto();
 else if(e.target.closest('#tuto-try,#tuto-spot')&&tour.tip?.label)tour.tip.action();
});
window.addEventListener('resize',scheduleTuto);
window.addEventListener('scroll',scheduleTuto,{passive:true});
let changelogRequest=null;
async function openChangelog(){
 const dialog=$('changelog'),body=$('changelog-body');
 if(!dialog.open){body.innerHTML=`<p class="busy">${t('Loading…')}</p>`;dialog.showModal();body.scrollTop=0}
 if(!changelogRequest)changelogRequest=fetch('/changelog').then(response=>{if(!response.ok)throw Error();return response.text()});
 try{body.innerHTML=renderChangelog(await changelogRequest)}catch{changelogRequest=null;body.innerHTML=`<p class="notice error" role="alert">${t('Could not load the latest changes.')}</p>`}
}
$('update-label').addEventListener('click',openChangelog);
$('changelog').addEventListener('close',()=>changelogRequest=null);
$('changelog').addEventListener('click',e=>{if(e.target===$('changelog')||e.target.closest('[data-changelog-close]'))$('changelog').close()});
$('update-button').addEventListener('click',async()=>{
 if(updateSubmitting||updateState.installing||updateState.ready)return;
 updateSubmitting=true;updateActionError='';renderUpdate();
 try{await api('/action',{action:'update'});updateState=await api('/update')}
 catch(e){updateActionError=e.message}
 finally{updateSubmitting=false;renderUpdate()}
});
 let renderedScreen='',refreshing=false,homeRefreshPending=false,linksPending=0,linksVersion=0,linksQueue=Promise.resolve(),confirmTimer=null;
// Guide videos play each part once, then move to the next part and wrap around.
function fadeInGuide(){
 const figure=document.querySelector('.guide-capture');if(!figure)return;
 figure.classList.add('is-entering');
 requestAnimationFrame(()=>requestAnimationFrame(()=>figure.classList.remove('is-entering')));
}
function bindGuideVideo(playback){
 const video=document.querySelector('video[data-guide-video]');if(!video)return;
 if(playback&&video.dataset.guideVideo===playback.id&&playback.time>0){try{video.currentTime=playback.time}catch{}if(!playback.paused)video.play().catch(()=>{})}
 if(video.hasAttribute('controls'))return;
 video.addEventListener('ended',()=>{
  if(state.screen==='onboarding'&&firstSetup.progress?.step==='web'){
   // Advance the demonstration only. The student confirms setup and the first result.
   if(!firstSetup.clip&&video.isConnected&&!tourDialog.open&&!$('lightbox').open){
    firstSetup.clip=1;render();fadeInGuide();
   }
   return;
  }
  if(state.screen!=='assistant'||state.assistantBusy)return;
  const figure=video.closest('.guide-capture');
  const advance=()=>{if(!video.isConnected||tourDialog.open){figure?.classList.remove('is-leaving');return}assistantJourney.step=(assistantJourney.step+1)%3;render();fadeInGuide()};
  if(!figure||window.matchMedia?.('(prefers-reduced-motion: reduce)').matches){advance();return}
  figure.classList.add('is-leaving');
  setTimeout(advance,200);
 });

}
function render(){
 renderUpdate();
 if(state.screen!=='home')tour.searching=false;
 const startup=$('app-startup'),startupSwitch=startup.querySelector('input');startup.hidden=false;$('app-startup-label').textContent=t('Launch at startup');startupSwitch.checked=state.autostart;startupSwitch.disabled=state.busy;
 const app=document.querySelector('.app'),isHome=state.screen==='home'||state.screen==='add-school';
 app.classList.toggle('tools-view',state.screen==='tools');app.classList.toggle('home-view',isHome);app.classList.toggle('links-view',state.screen==='links');app.classList.toggle('assistant-view',state.screen==='assistant');app.classList.toggle('service-view',state.screen==='service');
 app.classList.toggle('onboarding-view',state.screen==='onboarding');
 const screen=$('screen'),route=state.screen==='onboarding'?'onboarding:'+firstSetup.progress.step:state.screen+':'+state.service+':'+state.assistant;
 const active=document.activeElement;
 const nameSelection=active?.id==='f-profile_name'?[active.selectionStart,active.selectionEnd,active.selectionDirection]:null;
  const focus=active&&screen.contains(active)?{id:active.id,attr:['data-app','data-clip','data-setup','data-assistant-choose','data-screen','data-tools','data-copy','data-action','data-eye','data-help','data-open','data-account','data-add','data-assistant','data-guide-step','data-assistant-mode','data-assistant-scan','data-local-assistant','data-assistant-confirm','data-assistant-remove','data-assistant-cancel','name'].find(a=>active.hasAttribute(a)),value:null}:null;
 if(focus?.attr)focus.value=active.getAttribute(focus.attr);
  const previousVideo=screen.querySelector('video[data-guide-video]'),playback=previousVideo?{id:previousVideo.dataset.guideVideo,time:previousVideo.currentTime,paused:previousVideo.paused}:null;
  const helpOpen=screen.querySelector('.setup-help')?.open;
  screen.innerHTML=isHome?home():state.screen==='onboarding'?onboardingScreen():state.screen==='links'?linkScreen():state.screen==='tools'?toolsScreen():state.screen==='assistant'?assistantScreen():serviceScreen();
  if(helpOpen&&screen.querySelector('.setup-help'))screen.querySelector('.setup-help').open=true;
  localize(screen);
  if(state.screen==='assistant'&&localAssistants.mode==='local')alignLocalSetup();
 mindMapObserver?.disconnect();const mindMap=screen.querySelector('.mind-map');if(mindMap){mindMapObserver?.observe(mindMap);scheduleMindMap()}
 if(route!==renderedScreen){const heading=screen.querySelector('h1');if(heading){heading.tabIndex=-1;heading.focus({preventScroll:true})}window.scrollTo(0,0)}
 else if(focus){
  const target=focus.id?document.getElementById(focus.id):focus.attr?[...screen.querySelectorAll('['+focus.attr+']')].find(el=>el.getAttribute(focus.attr)===focus.value):null;
  target?.focus({preventScroll:true});
  if(nameSelection)target?.setSelectionRange(...nameSelection);
 }
  bindGuideVideo(playback);
 renderedScreen=route;homeRefreshPending=false;
 if(tourDialog.open)renderTuto();
}
let assistantsPreloaded=false;
async function refresh(background=false){
  if(refreshing)return;refreshing=true;const linkRequestVersion=linksVersion;
  if(!assistantsPreloaded){assistantsPreloaded=true;preloadAssistants()}
 try{
  const version=languageVersion,personalVersion=personalInstructions.version,setupRevision=firstSetup.revision,d=await api('/state');
  if(!languageLoaded){languageLoaded=true;if(version===languageVersion&&languages.includes(d.language)){language=d.language;updateLanguageControl()}}
  if(personalVersion===personalInstructions.version)updatePersonalFromState(d.personal_instructions);
   updateState=await api('/update').catch(()=>updateState);renderUpdate();
  // Polling may update status, but must never replace an active form or pending settings.
  const changed=JSON.stringify([state.accounts,state.link,state.localLink,state.tunnel,state.autostart,state.public,state.local])!==JSON.stringify([d.accounts,d.link,d.local_link,d.tunnel,d.autostart,d.public,d.local]);
  const added=firstSetup.adding&&d.accounts.length>state.accounts.length;
  state.accounts=d.accounts;state.link=d.link;state.localLink=d.local_link;if(!linksPending&&linkRequestVersion===linksVersion)state.tunnel=d.tunnel;
  const browserChanged=JSON.stringify(state.browserLogin)!==JSON.stringify(d.browser_login||null);
  state.browserLogin=d.browser_login||null;
  if(browserChanged&&state.browserLogin?.service===state.service){
    if(state.browserLogin.state==='connected'){state.accountId=state.browserLogin.id;state.editing=false;state.draft={};state.notice=null;state.health={text:'Connected'}}
   if(state.browserLogin.state==='manual'){if(state.browserLogin.origin)state.draft.url=state.browserLogin.origin;state.manualLogin=true;state.editing=true;state.notice={text:state.browserLogin.error,error:true}}
   if(state.browserLogin.state==='failed'){if(state.browserLogin.origin)state.draft.url=state.browserLogin.origin;state.notice={text:state.browserLogin.error,error:true};state.editing=true}
  }
  state.autostart=!!d.autostart;
   if((!background||state.screen!=='links')&&!linksPending&&linkRequestVersion===linksVersion){state.local=d.local;state.public=d.public}
  let progress=d.onboarding??null;
  if(['web','try_web'].includes(progress?.step)&&!Object.hasOwn(assistantInfo,progress.assistant)){
   progress={step:'choose',deferred:progress.deferred};
  }
  const setupChanged=!firstSetup.saving&&setupRevision===firstSetup.revision&&(
   JSON.stringify(progress)!==JSON.stringify(firstSetup.progress)||added||
   (state.screen==='onboarding'&&!d.accounts.some(account=>account.enabled!==false)));
  if(setupChanged){firstSetup.finished=false;showSetup(progress)}
  if(!state.accounts.length)firstSetup.finished=false;
  if(!background||setupChanged||(browserChanged&&state.screen==='service')){
   if(!background)state.verification=d.verification;
   render();
  }
   else if((changed||homeRefreshPending)&&!linksPending&&['home','links','assistant','onboarding'].includes(state.screen)){
    if(document.activeElement?.id==='school-find')homeRefreshPending=true;
    else render();
   }
   }catch(e){if(!background){state.notice={text:e.message,error:true};render()}}
 finally{refreshing=false}
}
const checkingAccounts=new Set();
async function checkSelected(){
 const service=state.service,id=state.accountId;
 const accountKey=`${service}:${id}`;
 if(checkingAccounts.has(accountKey))return;
 const current=()=>state.service===service&&state.accountId===id;
 checkingAccounts.add(accountKey);
 try{
  const r=await api('/action',{action:'check',service,id});
  if(current())state.health={text:r.message};
 }catch(e){
  if(e.message==='A connection operation is in progress. Wait for it to finish.')return;
  if(current())state.health={text:e.message,error:true};
 }finally{
  checkingAccounts.delete(accountKey);
  if(current()&&state.screen==='service'&&!state.editing)render();
 }
}
function openService(service,accountId,customSite=false){
 state.schoolIndex=-1;state.homePlatforms=false;state.homeMissing=false;
 state.service=service;state.screen='service';state.confirmDisconnect=false;state.manualLogin=false;
 state.editing=false;state.renaming=false;state.draft=customSite?(service==='ecoledirecte'?{url:'https://www.ecoledirecte.com',customSite:true}:{customSite:true}):{};state.visible={};state.help={};
 state.notice=null;state.health=null;
 const a=state.accounts.find(x=>x.service===service&&(accountId===undefined||x.id===accountId));
 state.accountId=a?.id||'';
 if(a&&state.browserLogin?.state!=='waiting')checkSelected();
 render();
}
async function send(data){
 if(state.busy)return;
 state.busy=true;render();
 try{
  const r=await api('/action',data);
  state.notice=r.message?{text:r.message}:null;
  if(r.browser_login){state.browserLogin=r.browser_login;state.screen='service'}
  if(r.verification){state.verification=r.verification;state.screen='service'}
  else if(['connect','verify','cancel','disconnect'].includes(data.action)){
   state.verification=null;
   if(data.action==='verify'){state.screen='home';state.editing=false}
   else if(data.action==='cancel'){state.browserLogin=null;if(state.screen!=='onboarding')state.screen='service'}
   else state.screen='home';
  }
  if(data.action==='connect')state.editing=false;
  if(data.action==='rename_account'){
   state.renaming=false;delete state.draft.profile_name;
   state.accounts=state.accounts.map(x=>x.service===data.service&&x.id===data.id?{...x,name:r.name??null}:x);
   $('live').textContent=t('Account name saved');
  }
  if(data.action==='service_enabled'&&typeof r.enabled==='boolean'){
   const account=state.accounts.find(a=>a.service===data.service&&a.id===data.id);
   if(account)account.enabled=r.enabled;
  }
  if(r.stop)state.notice={text:'student-mcp stopped'};
  await refresh();
 }catch(e){
  if(data.action==='autostart')state.autostart=!data.enabled;
  state.notice={text:e.message,error:true};
 }finally{
  state.busy=false;render();
 }
}
function finishRename(){
 const input=$('f-profile_name');
 if(!input||state.busy)return;
 const name=input.value;
 if(name===(selected()?.name||'')){state.renaming=false;delete state.draft.profile_name;render();return}
 return send({action:'rename_account',service:state.service,id:state.accountId,name});
}
// Saving replaces the controls. Keep the pressed button in place until its click.
document.addEventListener('mousedown',e=>{
 if(e.button===0&&state.renaming&&e.target.closest('.service-view button,.account-enabled'))e.preventDefault();
});
document.addEventListener('click',async e=>{
 if(state.renaming&&e.target.closest('.service-view button')){
  await finishRename();
  if(state.renaming){$('f-profile_name')?.focus();return}
 }
  const shot=e.target.closest('[data-lightbox]');
  if(shot){
   const lightbox=$('lightbox'),image=$('lightbox-image'),video=$('lightbox-video');
   if(shot.dataset.lightboxType==='video'){
    image.hidden=true;image.removeAttribute('src');
    video.hidden=false;video.src=shot.dataset.lightbox;video.poster=shot.dataset.lightboxPoster||'';video.currentTime=0;if(!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches)video.play().catch(()=>{});
   }else{
    video.pause();video.hidden=true;video.removeAttribute('src');
    image.hidden=false;image.src=shot.dataset.lightbox;image.alt=shot.querySelector('img')?.alt||t('Screenshot');
   }
   lightbox.showModal();$('lightbox').dataset.trigger=shot.dataset.lightbox;document.body.classList.add('lightbox-open');$('lightbox').querySelector('[data-lightbox-close]').focus();return
  }
  if(e.target.closest('[data-lightbox-close]')||e.target.id==='lightbox'){$('lightbox').close();return}
  if(e.target.closest('[data-skip-setup]')){
   firstRunSkipped=true;storage.set('student-mcp.first-run-skipped','1');render();
   document.querySelector('.tile')?.focus({preventScroll:true});return;
  }
  const setup=e.target.closest('[data-setup]');
  if(setup&&state.screen==='onboarding'){await setupAction(setup);return}
  if(e.target.closest('[data-assistant-choose]')){
   if(firstSetup.progress){
    if(!state.accounts.some(account=>account.enabled!==false)){openService(state.accounts[0].service,state.accounts[0].id);return}
    await saveSetup({...firstSetup.progress,deferred:false});
   }else openAssistant('chatgpt');
   return;
  }
  const guideStep=e.target.closest('[data-guide-step]');if(guideStep&&!state.assistantBusy){assistantJourney.step=Number(guideStep.dataset.guideStep);state.assistantConfirm=false;render();return}
  const guideNav=e.target.closest('[data-guide-next],[data-guide-previous]');
  if(guideNav&&!state.assistantBusy){
   const delta=guideNav.hasAttribute('data-guide-next')?1:-1;
   if(state.screen==='onboarding'&&firstSetup.progress?.step==='web'){
    firstSetup.clip=Math.max(0,Math.min(1,firstSetup.clip+delta));render();return;
   }
   assistantJourney.step=Math.max(0,Math.min(2,assistantJourney.step+delta));state.assistantConfirm=false;render();$('setup-title')?.focus({preventScroll:true});return;
  }
 const assistant=e.target.closest('[data-assistant]');if(assistant){openAssistant(assistant.dataset.assistant);return}
  const assistantMode=e.target.closest('[data-assistant-mode]');if(assistantMode&&!state.assistantBusy){localAssistants.mode=assistantMode.dataset.assistantMode;state.assistantRemoveConfirm=false;state.notice=null;render();if(localAssistants.mode==='local'&&!localAssistants.items)await preloadAssistants();return}
  if(e.target.closest('[data-assistant-scan]')){await scanAssistants();return}
  const localApp=e.target.closest('[data-local-assistant]');if(localApp&&!state.assistantBusy&&!localAssistants.scanning){localAssistants.selected=localAssistants.selected===localApp.dataset.localAssistant?null:localApp.dataset.localAssistant;state.assistantStatus=localAssistants.items.find(app=>app.assistant===localAssistants.selected);state.assistantConfirm=false;state.assistantRemoveConfirm=false;state.notice=null;render();if(localAssistants.selected)document.querySelector('.local-inline-action')?.focus();return}
  const assistantConfirm=e.target.closest('[data-assistant-confirm]');if(assistantConfirm&&!state.assistantBusy){await configureAssistant(assistantConfirm.dataset.assistantConfirm);return}
  const assistantRemove=e.target.closest('[data-assistant-remove]');if(assistantRemove&&!state.assistantBusy){await removeAssistant(assistantRemove.dataset.assistantRemove);return}
  if(e.target.closest('[data-assistant-remove-cancel]')&&!state.assistantBusy){state.assistantRemoveConfirm=false;render();return}
  const assistantRemoveConfirm=e.target.closest('[data-assistant-remove-confirm]');if(assistantRemoveConfirm&&!state.assistantBusy){await removeAssistant(assistantRemoveConfirm.dataset.assistantRemoveConfirm);return}
  if(e.target.closest('[data-assistant-cancel]')&&!state.assistantBusy){const id=localAssistants.selected;state.assistantConfirm=false;state.assistantRemoveConfirm=false;render();document.querySelector(`[data-local-assistant="${id}"]`)?.focus({preventScroll:true});return}
 if(e.target.closest('[data-tools]')){state.screen='tools';render();loadTools(state.service);return}
 if(e.target.closest('[data-tools-retry]')){loadTools(state.service);return}
 const schoolRow=e.target.closest('[data-school]');
 if(schoolRow){selectSchool(schoolRow.dataset.school==='custom'?null:visibleSchoolMatches[+schoolRow.dataset.school]);return}
 const copy=e.target.closest('[data-copy]');
 if(copy){
  e.stopPropagation();const local=copy.dataset.copy==='local',question=copy.dataset.copy==='question';
  const value=question?t('What assignments are due next?'):local?state.localLink:state.link;
  if(!value||(!question&&(local?!state.local:!publicLinkReady())))return;
   try{
    await navigator.clipboard.writeText(value);$('live').textContent=t('Copied');
     clearTimeout(copyFeedbackTimers.get(copy));
     copy.classList.add('copy-confirmed');
     if(!matchMedia('(prefers-reduced-motion: reduce)').matches)copy.querySelector('.copy-success svg').animate([{opacity:0,transform:'scale(.8)'},{opacity:1,transform:'scale(1)'}],{duration:180,easing:'cubic-bezier(0.23, 1, 0.32, 1)'});
     copyFeedbackTimers.set(copy,setTimeout(()=>copy.classList.remove('copy-confirmed'),1300));
   }
  catch{
   if(state.screen==='onboarding'){
    const field=document.createElement('textarea');
    field.readOnly=true;field.className='setup-manual-copy';field.value=value;
    field.setAttribute('aria-label',t('Copy failed. Select the text to copy it manually.'));
    copy.parentElement.querySelector('.setup-manual-copy')?.remove();
    copy.parentElement.append(field);field.focus();field.select();
    $('live').textContent=t('Copy failed. Select the text to copy it manually.');return;
   }
   state.notice={text:'Could not copy the link. Open link settings and select the link to copy it manually.',error:true};
  }
   if(state.notice?.error)render();return;
 }
 const coachClose=e.target.closest('[data-coach-dismiss]');
 if(coachClose){storage.set('student-mcp.coach-hidden','1');render();$('school-find')?.focus({preventScroll:true});return}
 const screen=e.target.closest('[data-screen]');
 if(screen){
  if(screen.dataset.screen==='home'&&state.verification){send({action:'cancel'});state.verification=null;}
  if(firstSetup.adding&&['home','onboarding'].includes(screen.dataset.screen))showSetup(firstSetup.progress);
  else state.screen=screen.dataset.screen;
  state.notice=null;render();return;
 }
 if(e.target.closest('[data-end-practice]')){endGuidedSearch();return}
 const opener=e.target.closest('[data-open]');if(opener){
  const guided=tour.searching,missing=state.homeMissing===true;
  openService(opener.dataset.open,firstSetup.adding||missing?'':undefined,missing);
  if(guided)openTuto($('settings-button'));
  else if(missing)$('f-url')?.focus({preventScroll:true});
  return;
 }
  const account=e.target.closest('[data-account]');if(account){if(account.dataset.account===state.accountId&&!state.editing){if(!state.busy){state.renaming=true;state.draft.profile_name=selected()?.name||'';state.notice=null;render();$('f-profile_name')?.focus();$('f-profile_name')?.select()}return}state.accountId=account.dataset.account;state.confirmDisconnect=false;state.editing=false;state.renaming=false;state.draft={};state.visible={};state.help={};state.health=null;state.notice=null;checkSelected();render();return}
 const adding=e.target.closest('[data-add]');
 if(adding||e.target.closest('[data-action="edit"]')){
  if(adding){state.accountId='';state.health=null}
  state.confirmDisconnect=false;state.notice=null;
   state.editing=true;state.renaming=false;state.manualLogin=!adding&&selected()?.manual_login===true;state.draft={url:selected()?.url||''};state.visible={};state.help={};
   state.schoolIndex=-1;
   render();($('school-find')||$('f-url'))?.focus();return;
 }
 const eye=e.target.closest('[data-eye]');
  if(eye){const name=eye.dataset.eye;state.visible[name]=!state.visible[name];const field=$('f-'+name);field.type=state.visible[name]?'text':'password';eye.querySelector('.eye-slash').toggleAttribute('hidden',state.visible[name]);eye.setAttribute('aria-label',t((state.visible[name]?'Hide ':'Show ')+field.labels[0].textContent));return}
 const help=e.target.closest('[data-help]');
 if(help){const name=help.dataset.help;state.help[name]=!state.help[name];render();return}
 const action=e.target.closest('[data-action]')?.dataset.action;
 if(action&&action!=='disconnect')state.confirmDisconnect=false;
 if(action==='manual-login'||action==='browser-login'||action==='school-search'){
  state.manualLogin=action==='manual-login';
  state.draft={url:action==='school-search'?'':state.draft.url||''};
  state.schoolIndex=-1;state.notice=null;state.visible={};
  render();($('school-find')||$('f-url'))?.focus();
 }
 else if(action==='cancel-disconnect'){state.confirmDisconnect=false;render();document.querySelector('[data-action="disconnect"]')?.focus()}
  else if(action==='cancel-rename'){state.renaming=false;delete state.draft.profile_name;state.notice=null;render();document.querySelector('[data-action="rename"]')?.focus()}
 else if(action==='disconnect'){const a=selected();if(!a)return;if(!state.confirmDisconnect){state.confirmDisconnect=true;render();$('live').textContent=t('Click again to disconnect this account.');clearTimeout(confirmTimer);confirmTimer=setTimeout(()=>{state.confirmDisconnect=false;if(state.screen==='service'&&!state.editing)render()},4000);return}clearTimeout(confirmTimer);state.confirmDisconnect=false;send({action,service:state.service,id:a.id})}
 else if(action==='resend'||action==='cancel'){send({action})}
 else if(action==='apply-links'){const local=document.querySelector('[name=local]').checked,publicOn=document.querySelector('[name=public]').checked;send({action:'links',local:local||publicOn,public:publicOn})}
 else if(action==='stop')send({action:'stop'});
});
document.addEventListener('submit',async e=>{
 if(e.target.id!=='profile-name-form')return;
 e.preventDefault();
 await finishRename();
 if(state.screen==='service')document.querySelector(state.renaming?'#f-profile_name':'.account-row.active [data-account]')?.focus();
});
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&state.assistantRemoveConfirm&&!state.assistantBusy){e.preventDefault();state.assistantRemoveConfirm=false;render();document.querySelector('[data-assistant-remove]')?.focus()}});
document.addEventListener('keydown',e=>{if(e.target.id==='f-profile_name'&&e.key==='Escape'){e.preventDefault();state.renaming=false;delete state.draft.profile_name;render();document.querySelector('.account-row.active [data-account]')?.focus()}});
document.addEventListener('focusout',e=>{
 if(e.target.id!=='f-profile_name')return;
 const {service,accountId}=state;
 // Let Tab reach its next control. A status refresh restores focus on a new input.
 requestAnimationFrame(()=>{
  const input=$('f-profile_name');
  if(!input||document.activeElement===input||state.service!==service||state.accountId!==accountId||state.busy)return;
  finishRename();
 });
});
document.addEventListener('change',async e=>{
 const control=e.target;
 if(control.name!=='service_enabled')return;
 const service=state.service,id=control.dataset.accountId,enabled=control.checked,focused=control===document.activeElement;
 if(!id)return;
 if(state.renaming){
  await finishRename();
  if(state.renaming){$('f-profile_name')?.focus();return}
 }
 // Keep the last confirmed access state until the server accepts the switch.
 await send({action:'service_enabled',service,id,enabled});
 if(focused&&document.activeElement===document.body&&state.service===service){
  const replacement=$(control.id);
  if(replacement?.dataset.accountId===id)replacement.focus({preventScroll:true});
 }
});
document.addEventListener('change',e=>{if(e.target.name==='local'||e.target.name==='public'){const local=e.target.name==='local'?e.target.checked:state.local,publicOn=e.target.name==='public'?e.target.checked:state.public,version=++linksVersion;state.local=local;state.public=publicOn;if(e.target.name==='public')state.tunnel=publicOn?'Starting':'Stopped';linksPending++;render();linksQueue=linksQueue.catch(()=>{}).then(()=>api('/action',{action:'links',local,public:publicOn})).then(async()=>{if(version===linksVersion){linksPending=0;await refresh()}},async err=>{if(version===linksVersion){linksPending=0;state.notice={text:err.message,error:true};await refresh();render()}})}else if(e.target.name==='autostart'){state.autostart=e.target.checked;send({action:'autostart',enabled:state.autostart})}});
document.addEventListener('input',e=>{
 const {name,value,form}=e.target;
 if(name)state.draft[name]=value;
 if(e.target.id==='school-find'){
  // Editing a selected name must invalidate its address before Enter or submit.
  if(form)state.draft.url='';
  state.schoolIndex=-1;renderFindList();
 }
 if(form?.id==='browser-connect-form'){
  if(name==='url')state.draft.customSite=true;
  form.querySelector('[type="submit"]').disabled=state.busy||!state.draft.url?.trim();
 }
 if(form?.id==='connect-form')form.querySelector('[type="submit"]').disabled=state.busy||!manualReady(Object.fromEntries(new FormData(form)));
});
document.addEventListener('mousedown',e=>{if(e.target.closest('.find-row'))e.preventDefault()});
document.addEventListener('keydown',e=>{
 const input=e.target.closest&&e.target.closest('#school-find');if(!input||e.isComposing)return;
 const options=$('find-list').querySelectorAll('[role="option"]');
 if(e.key==='ArrowDown'||e.key==='ArrowUp'){
  if(!options.length)return;
  e.preventDefault();
  const start=state.schoolIndex<0&&e.key==='ArrowUp'?0:state.schoolIndex;
  state.schoolIndex=(start+(e.key==='ArrowDown'?1:-1)+options.length)%options.length;
  renderFindList();return;
 }
 if(e.key==='Enter'&&options.length){e.preventDefault();(options[state.schoolIndex]||options[0]).click();return}
 if(e.key==='Escape'&&input.value){e.preventDefault();input.value='';input.dispatchEvent(new Event('input',{bubbles:true}))}
 else if(e.key==='Escape'&&tour.searching){e.preventDefault();endGuidedSearch()}
});
document.addEventListener('submit',e=>{
 const form=e.target;
 if(form.id==='browser-connect-form'){
  e.preventDefault();
  const school=loginSchool();
  const address=form.elements.url?.value??(school&&form.elements.loginQuery.value===school.n?school.u:'');
  const url=normalizeUrl(address,state.service);
  if(url)send({action:'browser_connect',service:state.service,id:state.accountId||'',url});
 }else if(form.id==='connect-form'){
  e.preventDefault();
  const d=Object.fromEntries(new FormData(form));
  if(!manualReady(d))return;
  for(const name of ['password','token'])state.draft[name]='';
  send({...d,service:state.service,action:'connect',id:state.accountId||'',url:normalizeUrl(d.url,state.service)});
 }else if(form.id==='verify-form'){
  e.preventDefault();const code=form.elements.code.value;state.draft.code='';send({action:'verify',code});
 }
});
refresh();const timer=setInterval(()=>{if(!document.hidden&&!state.busy)refresh(true)},1500);
