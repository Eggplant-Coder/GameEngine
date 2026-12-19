"""One-viewer local WebSocket bridge. It never serves arbitrary paths or files.

Only the fixed foreground input stream is accessible to a connected player.
The administrative pipe and match snapshots stay in this process.
"""
import base64
import hashlib
import json
import secrets
import socket
import socketserver
import struct
import threading
from http.server import BaseHTTPRequestHandler
from urllib.parse import urlencode
from launch import ENTRY

_WS="258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
def _message(payload,opcode=1):
    n=len(payload)
    if n<126:return bytes([128+opcode,n])+payload
    if n<65536:return struct.pack('!BBH',128+opcode,126,n)+payload
    return struct.pack('!BBQ',128+opcode,127,n)+payload

def _receive(file):
    header=file.read(2)
    if not header:raise EOFError()
    if len(header)!=2 or header[0]&0xf0!=0x80 or not header[1]&128:raise ValueError()
    op=header[0]&15
    n=header[1]&127
    if n==126:n=struct.unpack('!H',file.read(2))[0]
    if n==127:n=struct.unpack('!Q',file.read(8))[0]
    if n>125_000 or op not in (1,8,9,10) or op>=8 and n>125:raise ValueError()
    mask=file.read(4)
    data=file.read(n)
    if len(data)!=n or len(mask)!=4:raise EOFError()
    return op,bytes(v^mask[i%4] for i,v in enumerate(data))

class LocalServer(socketserver.ThreadingTCPServer):
    daemon_threads=True
    allow_reuse_address=False
class Handler(BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def log_message(self,*args):pass
    def do_GET(self):
        gate=self.server.gate
        key=self.headers.get('Sec-WebSocket-Key','')
        if not (secrets.compare_digest(self.path,'/'+gate.token) and
                self.headers.get('Upgrade','').lower()=='websocket' and
                self.headers.get('Sec-WebSocket-Version')=='13' and len(key)==24 and
                self.headers.get('Origin','null')=='null'):
            self.send_error(403);return
        if not gate.client.acquire(blocking=False):
            self.send_error(409);return
        try:
            self.connection.setsockopt(socket.IPPROTO_TCP,socket.TCP_NODELAY,1)
            self.send_response(101)
            self.send_header('Upgrade','websocket')
            self.send_header('Connection','Upgrade')
            self.send_header('Sec-WebSocket-Accept',base64.b64encode(hashlib.sha1((key+_WS).encode('ascii')).digest()).decode('ascii'))
            self.end_headers()
            self.close_connection=True
            gate.disconnected.clear()
            gate.peer=self.connection;gate.ready.set()
            while not gate.closing.is_set():
                op,payload=_receive(self.rfile)
                if op==8:break
                if op==9:gate.emit(payload,10);continue
                if op!=1:continue
                if gate.stream:
                    gate.stream.send_bytes(payload)
                else:
                    cmd=json.loads(payload)
                    if cmd.get('op')=='seat' and 0<=cmd.get('seat',-1)<10:gate.seat=cmd['seat']
                    if cmd.get('op')=='watch' and isinstance(cmd.get('index'),int):gate.index=cmd['index']
        except (OSError,ValueError,EOFError,struct.error):pass
        finally:
            gate.disconnected.set();gate.peer=None;gate.ready.clear();gate.client.release()

class Gateway:
    def __init__(self,stream=None):
        self.stream=stream
        self.ready=threading.Event()
        self.disconnected=threading.Event()
        self.closing=threading.Event()
        self.peer=None;self.client=threading.Lock();self._write=threading.Lock()
        self.seat=0;self.index=0;self.frames=0;self.sent=0;self.stream_error=None
        self.token=secrets.token_hex(24)
        self.server=LocalServer(('127.0.0.1',0),Handler)
        self.server.gate=self
        self.worker=threading.Thread(target=self.server.serve_forever,kwargs={'poll_interval':0.1},daemon=True)
        self.worker.start()
        if stream:
            self.pipe=threading.Thread(target=self._pump,daemon=True)
            self.pipe.start()
    def url(self,*,seat=0,seed=7001,measure=False,count=1,extra=None):
        self.seat=seat
        params=dict(live='play' if self.stream else 'watch',port=self.server.server_address[1],seat=seat,seed=seed,worlds=count)
        if measure:params['measure']=1
        if extra:params.update(extra)
        return ENTRY.as_uri()+'?'+urlencode(params)+'#'+self.token
    def emit(self,record,op=1):
        peer=self.peer
        if not peer:return False
        data=record if isinstance(record,bytes) else json.dumps(record,separators=(',',':')).encode()
        try:
            with self._write:peer.sendall(_message(data,op))
            self.frames+=1;self.sent+=len(data)
            return True
        except OSError:
            self.disconnected.set()
            return False
    def _pump(self):
        try:
            while not self.closing.is_set():
                record=self.stream.read_bytes()
                if self.ready.is_set():self.emit(record)
        except (OSError,ValueError,EOFError,RuntimeError) as e:
            if not self.closing.is_set():
                self.stream_error=str(e);self.disconnected.set()
    def close(self):
        self.closing.set()
        if self.peer:
            try:self.peer.shutdown(socket.SHUT_RDWR)
            except OSError:pass
        self.server.shutdown()
        self.server.server_close()
        self.worker.join(2)
    def __enter__(self):return self
    def __exit__(self,*e):self.close()
