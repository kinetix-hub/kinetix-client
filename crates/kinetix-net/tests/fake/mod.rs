// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};

use kinetix_net::{Link, Target};
use kinetix_protocol::{Input, Key, LoginRequest, Receiving, Sending, ServerKey, body_size};
use num_bigint::BigUint;

const EXPONENT: u32 = 65_537;

/// A key that protects nothing: its primes are 2^521 - 1 and 2^503 - 91.
fn primes() -> [BigUint; 2] {
    let power = |bits: u32| BigUint::from(1u8) << bits;
    [power(521) - 1u8, power(503) - 91u32]
}

fn open_secret(block: &[u8]) -> Vec<u8> {
    let [first, second] = primes();
    let around = (&first - 1u8) * (&second - 1u8);
    let private = BigUint::from(EXPONENT).modinv(&around).unwrap();
    let secret = BigUint::from_bytes_be(block).modpow(&private, &(first * second)).to_bytes_be();
    [vec![0; 128 - secret.len()], secret].concat()
}

/// A message that is not hidden, with its checksum.
pub fn frame(message: &[u8]) -> Vec<u8> {
    let size = (message.len() + 1).next_multiple_of(8);
    let mut blocks = vec![(size - message.len() - 1) as u8];
    blocks.extend(message);
    blocks.resize(size, 0);
    let (low, high) = blocks.iter().fold((1u32, 0u32), |(low, high), &byte| {
        let low = (low + u32::from(byte)) % 65_521;
        (low, (high + low) % 65_521)
    });
    [&((size / 8) as u16).to_le_bytes()[..], &(high << 16 | low).to_le_bytes(), &blocks].concat()
}

pub fn entered() -> Vec<u8> {
    let speed = [3, 0xFF, 0xFF, 0xFF, 0x7F].repeat(3);
    [&[0x17, 9, 0, 0, 0, 50, 0][..], &speed, &[0, 0, 0, 0, 25, 0, 0]].concat()
}

pub fn open(host: &str, port: u16) -> Link {
    let [first, second] = primes();
    let key = ServerKey::from_hex(&format!("{:x}", first * second)).unwrap();
    let target = Target { address: format!("{host}:{port}"), world: "Test".into(), key };
    let request = LoginRequest { session: "secret".into(), character: "Olá".into(), assets: String::new() };
    Link::open(target, request, || {}).unwrap()
}

pub fn link_to() -> (TcpListener, Link) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, open("127.0.0.1", port))
}

pub struct Server {
    pub stream: TcpStream,
    pub sending: Sending,
    receiving: Receiving,
    pub world: String,
    pub session: String,
    pub character: String,
}

impl Server {
    /// Takes one client until its login is read.
    pub fn accept(listener: &TcpListener) -> Self {
        let (mut stream, _) = listener.accept().unwrap();
        stream.write_all(&frame(&[0x1F, 1, 2, 3, 4, 5])).unwrap();
        let mut world = Vec::new();
        while world.last() != Some(&b'\n') {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            world.extend(byte);
        }
        let body = read(&mut stream);
        assert_eq!(body[..4], [0; 4], "the login is number 0");
        let filling = usize::from(body[4]);
        let login = &body[5..body.len() - filling];
        let secret = open_secret(&login[login.len() - 128..]);
        let mut input = Input::new(&secret);
        assert_eq!(input.u8(), Ok(0));
        let key = Key::new(input.take(16).unwrap().try_into().unwrap());
        assert_eq!(input.u8(), Ok(0));
        let (session, character) = (input.text().unwrap(), input.text().unwrap());
        assert_eq!(input.take(5), Ok(&[1, 2, 3, 4, 5][..]), "the challenge comes back");
        world.pop();
        let world = String::from_utf8(world).unwrap();
        let (sending, receiving) = (Sending::new(key.clone()), Receiving::new(key));
        Self { stream, sending, receiving, world, session, character }
    }

    pub fn send(&mut self, message: &[u8]) {
        let bytes = self.sending.seal(message).unwrap();
        // Fails when the client left, which some tests want.
        let _ = self.stream.write_all(&bytes);
    }

    pub fn receive(&mut self) -> Vec<u8> {
        self.receiving.open(&mut read(&mut self.stream)).unwrap().to_vec()
    }

    pub fn wait_for_the_end(&mut self) {
        let _ = self.stream.read_to_end(&mut Vec::new());
    }
}

fn read(stream: &mut TcpStream) -> Vec<u8> {
    let mut size = [0; 2];
    stream.read_exact(&mut size).unwrap();
    let mut body = vec![0; body_size(size)];
    stream.read_exact(&mut body).unwrap();
    body
}
