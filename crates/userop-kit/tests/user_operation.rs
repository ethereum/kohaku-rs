#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use alloy::{
    primitives::{Address, B256, Bytes, U256},
    providers::{Provider, RootProvider},
    signers::local::PrivateKeySigner,
    sol,
};
use kohaku_fork_kit::Fork;
use kohaku_userop_kit::{
    SignedUserOperation, UserOperation, UserOperationRequest,
    bundler::{Bundler, Pimlico},
    smart_account::{Call, SIMPLE_7702_ACCOUNT_IMPLEMENTATION_V08, Simple7702Account},
};

sol! {
    #[sol(rpc)]
    contract EntryPoint {
        struct PackedUserOperation {
            address sender;
            uint256 nonce;
            bytes initCode;
            bytes callData;
            bytes32 accountGasLimits;
            uint256 preVerificationGas;
            bytes32 gasFees;
            bytes paymasterAndData;
            bytes signature;
        }

        function getUserOpHash(PackedUserOperation calldata userOp) external view returns (bytes32);
    }
}

#[tokio::test]
async fn hash_matches_entry_point_user_op_hash() -> anyhow::Result<()> {
    let fork = Fork::spawn().await?;
    let entry_point = EntryPoint::new(fork.entry_point().await?, fork.provider());
    let user_op = UserOperation {
        sender: Address::repeat_byte(0x11),
        nonce: U256::from(1),
        factory: Some(Address::repeat_byte(0x22)),
        factory_data: Some(Bytes::from_static(b"factory data")),
        call_data: Bytes::from_static(b"call data"),
        call_gas_limit: 2,
        verification_gas_limit: 3,
        pre_verification_gas: 4,
        max_fee_per_gas: 5,
        max_priority_fee_per_gas: 6,
        paymaster: Some(Address::repeat_byte(0x33)),
        paymaster_verification_gas_limit: Some(7),
        paymaster_post_op_gas_limit: Some(8),
        paymaster_data: Some(Bytes::from_static(b"paymaster data")),
        ..Default::default()
    };
    let packed = user_op.to_packed();
    let packed = EntryPoint::PackedUserOperation {
        sender: packed.sender,
        nonce: packed.nonce,
        initCode: packed.initCode,
        callData: packed.callData,
        accountGasLimits: packed.accountGasLimits,
        preVerificationGas: packed.preVerificationGas,
        gasFees: packed.gasFees,
        paymasterAndData: packed.paymasterAndData,
        signature: Bytes::new(),
    };

    let expected: B256 = entry_point.getUserOpHash(packed).call().await?;
    let signed =
        SignedUserOperation::new_unchecked(user_op, *entry_point.address(), fork.chain_id());

    assert_eq!(signed.hash(), expected);
    Ok(())
}

#[tokio::test]
async fn sends_user_operation_through_bundler() -> anyhow::Result<()> {
    let fork = Fork::spawn().await?;
    let provider = fork.provider();
    let bundler = Pimlico::new(RootProvider::new_http(fork.alto().await?.url().clone()));
    let owner = PrivateKeySigner::random();
    fork.fund(owner.address(), U256::from(10_u128.pow(18)))
        .await?;
    let account = Simple7702Account::new(
        provider.clone(),
        owner.address(),
        SIMPLE_7702_ACCOUNT_IMPLEMENTATION_V08,
        fork.chain_id(),
    );
    let recipient = Address::repeat_byte(0x44);
    let request = UserOperationRequest::default().with_calls([Call {
        to: recipient,
        value: U256::from(1_000),
        ..Default::default()
    }]);

    let operation = bundler.prepare(&account, request).await?;
    let signed = operation.sign(&owner).await?;
    bundler
        .send_user_operation(&signed)
        .await?
        .with_poll_interval(Duration::from_millis(100))
        .get_receipt()
        .await?;

    assert_eq!(provider.get_balance(recipient).await?, U256::from(1_000));
    Ok(())
}
