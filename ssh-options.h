/* Dropbear for the Kindle: no password at all, a shell only, and its own folder for its keys. */
#define DROPBEAR_SVR_PASSWORD_AUTH 0
#define DROPBEAR_X11FWD 0
#define DROPBEAR_SVR_AGENTFWD 0
#define DROPBEAR_SVR_LOCALTCPFWD 0
#define DROPBEAR_SVR_REMOTETCPFWD 0
#define DROPBEAR_SVR_LOCALSTREAMFWD 0
#define DROPBEAR_SVR_REMOTESTREAMFWD 0
#define DROPBEAR_SVR_DROP_PRIVS 0
#define DROPBEAR_SFTPSERVER 0
#define INETD_MODE 0
#define RSA_PRIV_FILENAME "/var/local/felix/ssh/host-rsa"
#define ECDSA_PRIV_FILENAME "/var/local/felix/ssh/host-ecdsa"
#define ED25519_PRIV_FILENAME "/var/local/felix/ssh/host-ed25519"
