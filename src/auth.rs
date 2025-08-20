use crate::models::{User, UserRole};
use bcrypt::{hash, verify, DEFAULT_COST};
use uuid::Uuid;
use chrono::Utc;
use anyhow::Result;

pub struct AuthService;

impl AuthService {
    pub fn hash_password(password: &str) -> Result<String> {
        let hashed = hash(password, DEFAULT_COST)?;
        Ok(hashed)
    }

    pub fn verify_password(password: &str, hash: &str) -> Result<bool> {
        let is_valid = verify(password, hash)?;
        Ok(is_valid)
    }

    pub fn create_user(
        username: String,
        password: String,
        name: String,
        role: UserRole,
        email: Option<String>,
    ) -> Result<User> {
        let password_hash = Self::hash_password(&password)?;
        
        let user = User {
            id: Uuid::new_v4().to_string(),
            username,
            password_hash,
            name,
            role,
            email,
            created_at: Utc::now().to_rfc3339(),
        };
        
        Ok(user)
    }

    pub fn authenticate_user(username: &str, password: &str, users: &[User]) -> Result<Option<User>> {
        if let Some(user) = users.iter().find(|u| u.username == username) {
            if Self::verify_password(password, &user.password_hash)? {
                return Ok(Some(user.clone()));
            }
        }
        Ok(None)
    }

    pub fn validate_username(username: &str) -> bool {
        !username.is_empty() && username.len() >= 3 && username.len() <= 50
    }

    pub fn validate_password(password: &str) -> bool {
        password.len() >= 6 && password.len() <= 100
    }

    pub fn validate_email(email: &str) -> bool {
        email.contains('@') && email.contains('.') && email.len() > 5
    }
}
