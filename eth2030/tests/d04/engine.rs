//! Exercise the shipped binary on loopback with a fresh, private test chain.
use super::*;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::json;
use std::{
    fs,
    net::TcpListener,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{process::Command, time::sleep};

fn port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

struct Rpc {
    client: reqwest::Client,
    public: String,
    auth: String,
    jwt: String,
}

impl Rpc {
    async fn response(&self, engine: bool, method: &str, params: Value) -> eyre::Result<Value> {
        let mut req = self
            .client
            .post(if engine { &self.auth } else { &self.public });
        if engine {
            req = req.bearer_auth(&self.jwt);
        }
        Ok(req
            .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    async fn call(&self, method: &str, params: Value) -> eyre::Result<Value> {
        let res = self
            .response(method.starts_with("engine_"), method, params)
            .await?;
        eyre::ensure!(res.get("result").is_some(), "{method} failed with {res}");
        Ok(res["result"].clone())
    }
}

#[tokio::test]
async fn authenticated_payload_round_trip() -> eyre::Result<()> {
    let dir = tempfile::tempdir()?;
    let key = SigningKey::from_bytes(&[1u8; 32].into())?;
    let sender = Address::from_slice(
        &keccak(&key.verifying_key().to_encoded_point(false).as_bytes()[1..]).0[12..],
    );
    let root = H256::repeat_byte(0x22);
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut g = genesis(31580, now - 6, root)?;
    g.alloc.insert(
        sender,
        GenesisAccount {
            nonce: 0,
            balance: U256::from(2_000_000_000_000_000_000u64),
            code: Default::default(),
            storage: Default::default(),
        },
    );
    let manifest = Manifest::new(&g, root, 12, 4);
    let secret = rand::random::<[u8; 32]>();
    for (file, data) in [
        ("genesis.json", serde_json::to_vec(&g)?),
        ("orbit.json", serde_json::to_vec(&manifest)?),
        ("jwt.hex", hex::encode(secret).into_bytes()),
    ] {
        fs::write(dir.path().join(file), data)?;
    }
    let (public, auth) = (port(), port());
    let rpc = Rpc {
        client: reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(8))
            .build()?,
        public: format!("http://127.0.0.1:{public}"),
        auth: format!("http://127.0.0.1:{auth}"),
        jwt: encode(
            &Header::default(),
            &json!({"iat":now}),
            &EncodingKey::from_secret(&secret),
        )?,
    };
    let mut el = Command::new(env!("CARGO_BIN_EXE_eth2030-ethrex"))
        .current_dir(dir.path())
        .kill_on_drop(true)
        .args([
            "--network",
            "genesis.json",
            "--orbit-manifest",
            "orbit.json",
            "--datadir",
            "memory",
            "--p2p.disabled",
            "--http.addr",
            "127.0.0.1",
            "--http.port",
            &public.to_string(),
            "--authrpc.addr",
            "127.0.0.1",
            "--authrpc.port",
            &auth.to_string(),
            "--authrpc.jwtsecret",
            "jwt.hex",
        ])
        .spawn()?;
    for _ in 0..120 {
        eyre::ensure!(el.try_wait()?.is_none(), "node exited on startup");
        if rpc.call("eth_chainId", json!([])).await.is_ok() {
            break;
        }
        sleep(Duration::from_millis(100)).await;
    }
    let method = "engine_getOrbitManifestV1";
    assert_eq!(
        rpc.call(method, json!([])).await?,
        serde_json::to_value(&manifest)?
    );
    assert!(
        rpc.response(false, method, json!([]))
            .await?
            .get("error")
            .is_some()
    );
    assert!(
        rpc.response(true, method, json!([1]))
            .await?
            .get("error")
            .is_some()
    );
    let parent = g.get_block().hash();
    let mut choice =
        json!({"headBlockHash":parent,"safeBlockHash":parent,"finalizedBlockHash":parent});
    let fcu = "engine_forkchoiceUpdatedV4";
    assert_eq!(
        rpc.call(fcu, json!([choice, null])).await?["payloadStatus"]["status"],
        "VALID"
    );
    let zero = H256::zero();
    let attrs = json!({"timestamp":format!("0x{now:x}"),"prevRandao":zero,"suggestedFeeRecipient":Address::zero(),
                      "withdrawals":[],"parentBeaconBlockRoot":zero,"slotNumber":"0x1",
                      "targetGasLimit":"0x1c9c380","inclusionListTransactions":[]});
    // Build a sibling from the same genesis before admitting the signed calls.
    let mut empty_attrs = attrs.clone();
    empty_attrs["prevRandao"] = json!(H256::repeat_byte(1));
    let empty = build(&rpc, &choice, &empty_attrs).await?;
    assert_eq!(empty["executionRequests"], json!([]));
    let sibling = &empty["executionPayload"];
    let mut expected = vec![];
    for (i, (c, q)) in cases().iter().zip(QUEUES).enumerate() {
        let record = bytes(c, "record");
        let tx = signed(
            &key,
            q.address(),
            i as u64,
            [record.clone(), bytes(c, "signature")].concat(),
        );
        let raw = format!("0x{}", hex::encode(tx.encode_canonical_to_vec()));
        rpc.call("eth_sendRawTransaction", json!([raw])).await?;
        expected.push(format!("0x{:02x}{}", q.tag, hex::encode(record)));
    }
    let bundle = build(&rpc, &choice, &attrs).await?;
    let block = &bundle["executionPayload"];
    assert_eq!(bundle["executionRequests"], json!(expected));
    let new_payload = "engine_newPayloadV5";
    for invalid in [
        json!(["0x07"]),
        json!(["0x0701"]),
        json!(["0x0a00"]),
        json!([expected[0], expected[0]]),
        json!([expected[1], expected[0]]),
    ] {
        let bad = rpc
            .response(true, new_payload, json!([block, [], zero, invalid]))
            .await?;
        assert_eq!(bad["error"]["code"], -32602, "{bad}");
    }
    let status = rpc
        .call(new_payload, json!([block, [], zero, expected]))
        .await?;
    assert_eq!(status["status"], "VALID", "{status}");
    assert_eq!(status["latestValidHash"], block["blockHash"]);
    choice["headBlockHash"] = block["blockHash"].clone();
    let ack = rpc.call(fcu, json!([choice, null])).await?;
    assert_eq!(ack["payloadStatus"]["latestValidHash"], block["blockHash"]);
    assert_eq!(rpc.call("eth_blockNumber", json!([])).await?, "0x1");
    let sibling_status = rpc
        .call(new_payload, json!([sibling, [], zero, []]))
        .await?;
    assert_eq!(sibling_status["status"], "VALID", "{sibling_status}");
    for (candidate, nonce) in [(sibling, "0x0"), (block, "0x3")] {
        choice["headBlockHash"] = candidate["blockHash"].clone();
        let ack = rpc.call(fcu, json!([choice, null])).await?;
        assert_eq!(
            ack["payloadStatus"]["latestValidHash"],
            candidate["blockHash"]
        );
        let head = rpc
            .call("eth_getBlockByNumber", json!(["latest", false]))
            .await?;
        assert_eq!(head["hash"], candidate["blockHash"]);
        assert_eq!(
            rpc.call("eth_getTransactionCount", json!([sender, "latest"]))
                .await?,
            nonce
        );
    }
    el.kill().await?;
    Ok(())
}

async fn build(rpc: &Rpc, choice: &Value, attrs: &Value) -> eyre::Result<Value> {
    let job = rpc
        .call("engine_forkchoiceUpdatedV4", json!([choice, attrs]))
        .await?;
    assert_eq!(job["payloadStatus"]["status"], "VALID", "{job}");
    sleep(Duration::from_millis(300)).await;
    rpc.call("engine_getPayloadV6", json!([job["payloadId"]]))
        .await
}
