"""Exercise the native transport with a local test-only TLS certificate. Requires cryptography."""
import datetime
import ipaddress
import os
from pathlib import Path
import ssl
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import rsa

requests = []


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        requests.append(self.path)
        self.send_response(302 if self.path == '/redirect' else 200)
        if self.path == '/redirect':
            self.send_header('Location', '/unexpected')
        data = b'{"ok":true}'
        self.send_header('Content-Length', str(len(data)))
        self.send_header('Content-Type', 'application/json')
        self.end_headers()
        self.wfile.write(data)


def run(binary, folder):
    name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, 'Elon local test')])
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    now = datetime.datetime.now(datetime.timezone.utc)
    ca_key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    ca_name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, 'Disposable test CA')])
    ca = (x509.CertificateBuilder().subject_name(ca_name).issuer_name(ca_name)
          .public_key(ca_key.public_key()).serial_number(x509.random_serial_number())
          .not_valid_before(now - datetime.timedelta(minutes=1))
          .not_valid_after(now + datetime.timedelta(hours=1))
          .add_extension(x509.BasicConstraints(ca=True, path_length=0), True)
          .sign(ca_key, hashes.SHA256()))
    trusted = folder / 'ca.pem'
    trusted.write_bytes(ca.public_bytes(serialization.Encoding.PEM))
    cert = (x509.CertificateBuilder().subject_name(name).issuer_name(ca_name)
            .public_key(key.public_key()).serial_number(x509.random_serial_number())
            .not_valid_before(now - datetime.timedelta(minutes=1))
            .not_valid_after(now + datetime.timedelta(hours=1))
            .add_extension(x509.SubjectAlternativeName([x509.IPAddress(ipaddress.ip_address('127.0.0.1'))]), False)
            .add_extension(x509.BasicConstraints(ca=False, path_length=None), True)
            .sign(ca_key, hashes.SHA256()))
    pem, private = folder / 'cert.pem', folder / 'key.pem'
    pem.write_bytes(cert.public_bytes(serialization.Encoding.PEM))
    private.write_bytes(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                         serialization.NoEncryption()))
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(pem, private)
    with HTTPServer(('127.0.0.1', 0), Handler) as server:
        server.socket = ctx.wrap_socket(server.socket, server_side=True)
        origin = f'https://127.0.0.1:{server.server_port}'
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            for mode, url in [('invalid', origin.replace('https:', 'http:')),
                              ('invalid', origin + '/outside'), ('invalid', 'https://example.invalid'),
                              ('untrusted', origin), ('trusted', origin)]:
                env = dict(os.environ, NYLRA_BACKEND_URL=url, ELON_TEST_TRANSPORT=mode)
                if mode == 'untrusted':
                    env.pop('NYLRA_DEV_CA', None)
                else:
                    env['NYLRA_DEV_CA'] = str(trusted)
                result = subprocess.run([binary, '--ignored', '--exact', 'auth::acceptance::isolated_transport_checks'],
                                        env=env, capture_output=True, timeout=30)
                if result.returncode or b'1 passed' not in result.stdout:
                    raise RuntimeError(f'{mode} failed: {result.stdout[-700:]}')
                print(mode, 'PASS')
            if requests != ['/ok', '/redirect']:
                raise RuntimeError('Unexpected HTTP request sequence')
            print('PASS only the trusted connection reached the local server. No redirect followed.')
        finally:
            server.shutdown()


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(strict=True), Path(tmp))
