use sha2::{Sha256, Digest};
use ed25519_dalek::{Signature, VerifyingKey};
use crate::metadata::{ImageMetadata};
use crate::protocol::Status;
use crate::vendor_keys::VENDOR_KEYS;


pub fn hash_image(image: &[u8]) -> [u8;32]{
    Sha256::digest(image).into()
}

pub fn verify_image_hash(image: &[u8], metadata: &ImageMetadata) -> Result<(), Status> {

    if hash_image(image) != metadata.hash{
        return Err(Status::InvalidHash);
    }

    Ok(())
}

pub fn verify_signature(metadata: &ImageMetadata) -> Result<(), Status> {
     if metadata.slot as usize >= VENDOR_KEYS.len(){
        return Err(Status::InvalidSlot);
    }

    let public_key = &VENDOR_KEYS[metadata.slot as usize];

    let verifying_key = match VerifyingKey::from_bytes(public_key){
        Ok(key) => key,
        Err(_) => return Err(Status::InvalidSignature),
    };

    let signature = Signature::from_bytes(&metadata.signature);
    let md = metadata.to_bytes();
    match verifying_key.verify_strict(&md[..56], &signature){
        Ok(()) => Ok(()),
        Err(_) => Err(Status::InvalidSignature)
    }
}
