use ruint::aliases::U256;
use serde::{Deserialize, Serialize};

use crate::merkle_tree::{MerkleProof, MerkleRoot, MerkleTree, MerkleTreeError, MerkleTreeState};

/// UTXO trees track the state of all notes in Railgun. New UTXOs are added as
/// leaves whenever new commitments are observed from the Railgun smart contracts.
#[derive(Clone)]
pub struct UtxoMerkleTree {
    inner: MerkleTree,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub struct UtxoLeafHash(U256);

impl UtxoMerkleTree {
    #[must_use]
    pub fn new(number: u32) -> Self {
        UtxoMerkleTree {
            inner: MerkleTree::new(number),
        }
    }

    pub fn from_state(state: MerkleTreeState) -> Result<Self, MerkleTreeError> {
        Ok(UtxoMerkleTree {
            inner: MerkleTree::from_state(state)?,
        })
    }

    #[must_use]
    pub fn number(&self) -> u32 {
        self.inner.number()
    }

    pub fn root(&self) -> Result<MerkleRoot, MerkleTreeError> {
        self.inner.root()
    }

    #[must_use]
    pub fn leaves_len(&self) -> usize {
        self.inner.leaves_len()
    }

    #[must_use]
    pub fn state(&self) -> MerkleTreeState {
        self.inner.state()
    }

    pub fn generate_proof(&self, leaf: UtxoLeafHash) -> Result<MerkleProof, MerkleTreeError> {
        self.inner.generate_proof(leaf.into())
    }

    /// Inclusion proof for the leaf at `index`, which must hold `leaf`. The contract accepts equal
    /// commitments, so the hash alone doesn't say which leaf a note is.
    pub(crate) fn generate_proof_at(
        &self,
        index: u32,
        leaf: UtxoLeafHash,
    ) -> Result<MerkleProof, MerkleTreeError> {
        let proof = self.inner.generate_proof_at(index as usize)?;
        if proof.leaf != leaf.0 {
            return Err(MerkleTreeError::MissingLeaf);
        }
        Ok(proof)
    }

    /// Append leaves to the end of the tree and immediately rebuild.
    pub fn insert_leaves(
        &mut self,
        leaves: &[UtxoLeafHash],
        start_position: usize,
    ) -> Result<(), MerkleTreeError> {
        let u256s: Vec<U256> = leaves.iter().map(|l| (*l).into()).collect();
        self.inner.insert_leaves(&u256s, start_position)
    }
}

impl From<U256> for UtxoLeafHash {
    fn from(value: U256) -> Self {
        UtxoLeafHash(value)
    }
}

impl From<UtxoLeafHash> for U256 {
    fn from(value: UtxoLeafHash) -> Self {
        value.0
    }
}
