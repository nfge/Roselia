pub const XSAVE_SIZE: usize = 2688;

#[repr(C, align(64))]
pub struct XSave(pub [u8; XSAVE_SIZE]);

impl XSave {
    pub const fn new() -> Self {
        let mut x = [0u8; XSAVE_SIZE];
        x[24]= 0x80;
        x[25]= 0x1F;
        Self(x)
    }
    
}