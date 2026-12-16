use std::{
    fmt::{Debug, Display},
    hash::Hash,
    ops::{Deref, DerefMut},
};

use crate::{
    DEFAULT_COMPILER_ADDRESS_SPACE_SIZE,
    codegen::allocate::allocate_string,
    error::{Spanned, codegen::CodeGenError, parser::ParserError},
    parser::{CustomItem, FunctionSignature, StatementVariant, StructAttributes},
};
use indexmap::{IndexMap, IndexSet};
use inkwell::{
    builder::Builder,
    context::Context,
    types::{BasicType, BasicTypeEnum},
    values::BasicValueEnum,
};
use num::Float;
use strum::{EnumDiscriminants, EnumTryAs};
use strum_macros::Display;

#[derive(Debug, Clone, Display, Default, Eq, Hash, PartialEq, EnumTryAs)]
pub enum Value
{
    I64(i64),
    F64(NotNan<f64>),
    U64(u64),

    I32(i32),
    F32(NotNan<f32>),
    U32(u32),

    I16(i16),
    F16(NotNan<f16>),
    U16(u16),

    U8(u8),

    String(String),
    Boolean(bool),

    #[default]
    Void,

    Struct
    {
        name: String,
        fields: OrdMap<String, Type>,
        values: OrdMap<String, Box<Spanned<StatementVariant>>>,
        attributes: StructAttributes,
    },

    /// First item is the type of the array
    /// Second item is the length
    Array
    {
        ty: Box<Type>,
        len: usize,
    },
    Enum
    {
        name: String,
        ty: Type,
        variants: OrdMap<String, Spanned<StatementVariant>>,
    },
    Pointer
    {
        address: usize,
        ty: Option<Box<Type>>,
    },
}

#[derive(Debug, Clone)]
pub struct NotNan<T>(T);

impl<T: Float> NotNan<T>
{
    pub fn new(inner: T) -> Result<Self, ParserError>
    {
        if inner.is_nan() {
            return Err(ParserError::FloatIsNAN);
        }

        Ok(Self(inner))
    }
}

impl NotNan<f16>
{
    pub fn new_f16(inner: f16) -> Result<Self, ParserError>
    {
        if inner.is_nan() {
            return Err(ParserError::FloatIsNAN);
        }

        Ok(Self(inner))
    }
}

impl<T: Debug + PartialEq> PartialEq for NotNan<T>
{
    fn eq(&self, other: &Self) -> bool
    {
        self.0 == other.0
    }
}

impl<T> Deref for NotNan<T>
{
    type Target = T;

    fn deref(&self) -> &Self::Target
    {
        &self.0
    }
}

impl<T> DerefMut for NotNan<T>
{
    fn deref_mut(&mut self) -> &mut Self::Target
    {
        &mut self.0
    }
}

impl From<f64> for NotNan<f64>
{
    fn from(value: f64) -> Self
    {
        Self(value)
    }
}

impl From<f32> for NotNan<f32>
{
    fn from(value: f32) -> Self
    {
        Self(value)
    }
}

impl From<f16> for NotNan<f16>
{
    fn from(value: f16) -> Self
    {
        Self(value)
    }
}

impl<T: FloatBits> Hash for NotNan<T>
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H)
    {
        state.write_u64(self.0.to_bits());
    }
}

trait FloatBits
{
    fn to_bits(&self) -> u64;
}

impl FloatBits for f16
{
    fn to_bits(&self) -> u64
    {
        f16::to_bits(*self) as u64
    }
}

impl FloatBits for f32
{
    fn to_bits(&self) -> u64
    {
        f32::to_bits(*self) as u64
    }
}

impl FloatBits for f64
{
    fn to_bits(&self) -> u64
    {
        f64::to_bits(*self)
    }
}

impl<T: PartialEq + Debug> Eq for NotNan<T> {}

impl Value
{
    pub fn into_inkwell_value<'ctx>(
        &self,
        builder: &Builder<'ctx>,
        ctx: &'ctx Context,
    ) -> anyhow::Result<BasicValueEnum<'ctx>>
    {
        Ok(match self {
            Value::I64(value) => {
                BasicValueEnum::IntValue(ctx.i64_type().const_int(*value as u64, true))
            },
            Value::F64(value) => BasicValueEnum::FloatValue(ctx.f64_type().const_float(value.0)),
            Value::U64(value) => BasicValueEnum::IntValue(ctx.i64_type().const_int(*value, false)),
            Value::I32(value) => {
                BasicValueEnum::IntValue(ctx.i32_type().const_int(*value as u64, true))
            },
            Value::F32(value) => {
                BasicValueEnum::FloatValue(ctx.f32_type().const_float(value.0 as f64))
            },
            Value::U32(value) => {
                BasicValueEnum::IntValue(ctx.i32_type().const_int(*value as u64, false))
            },
            Value::I16(value) => {
                BasicValueEnum::IntValue(ctx.i16_type().const_int(*value as u64, true))
            },
            Value::F16(value) => {
                BasicValueEnum::FloatValue(ctx.f16_type().const_float(value.0 as f64))
            },
            Value::U16(value) => {
                BasicValueEnum::IntValue(ctx.i16_type().const_int(*value as u64, false))
            },
            Value::U8(value) => {
                BasicValueEnum::IntValue(ctx.i8_type().const_int(*value as u64, false))
            },
            Value::String(value) => {
                let array = allocate_string(ctx.i8_type(), value);
                let array_type = array.get_type();

                // Allocate stack storage for the array
                let array_ptr = builder.build_alloca(array_type, "array_ptr")?;

                // Store the array value
                builder.build_store(array_ptr, array)?;

                let zero = ctx.i32_type().const_zero();

                // Get pointer to first element
                let ptr = unsafe {
                    builder.build_in_bounds_gep(
                        array_type,
                        array_ptr,
                        &[zero, zero],
                        "first_element_ptr",
                    )?
                };

                BasicValueEnum::PointerValue(ptr)
            },
            Value::Boolean(value) => {
                BasicValueEnum::IntValue(ctx.bool_type().const_int(*value as u64, false))
            },
            Value::Void => {
                BasicValueEnum::PointerValue(
                    ctx.ptr_type(DEFAULT_COMPILER_ADDRESS_SPACE_SIZE.into())
                        .const_zero(),
                )
            },
            Value::Struct {
                name: _,
                fields: _,
                values: _,
                attributes: _,
            } => {
                todo!()
            },
            Value::Array { ty: _, len: _ } => {
                todo!()
            },
            Value::Enum {
                name,
                ty: _,
                variants,
            } => {
                variants.get(name);
                todo!()
            },
            Value::Pointer { address, ty: _ } => {
                let builder = ctx.create_builder();
                let ptr = builder.build_int_to_ptr(
                    ctx.i64_type().const_int(*address as u64, false),
                    ctx.ptr_type(DEFAULT_COMPILER_ADDRESS_SPACE_SIZE.into()),
                    "raw_ptr",
                )?;

                BasicValueEnum::PointerValue(ptr)
            },
        })
    }

    pub fn get_type(&self) -> Type
    {
        match self {
            Value::I64(_) => Type::I64,
            Value::F64(_) => Type::F64,
            Value::U64(_) => Type::U64,
            Value::I32(_) => Type::I32,
            Value::F32(_) => Type::F32,
            Value::U32(_) => Type::U32,
            Value::I16(_) => Type::I16,
            Value::F16(_) => Type::F16,
            Value::U16(_) => Type::U16,
            Value::U8(_) => Type::U8,
            Value::String(_) => Type::String,
            Value::Boolean(_) => Type::Boolean,
            Value::Void => Type::Void,
            Value::Struct {
                name,
                fields,
                values: _,
                attributes,
            } => {
                let mut struct_field_ty_list = OrdMap::new();

                for (name, ty) in fields.iter() {
                    struct_field_ty_list.insert(name.clone(), ty.clone());
                }

                Type::Struct {
                    name: name.clone(),
                    fields: struct_field_ty_list,
                    attributes: Box::new(attributes.clone()),
                }
            },
            Value::Array { ty, len } => {
                Type::Array {
                    ty: ty.clone(),
                    len: *len,
                }
            },
            Value::Enum { name, ty, variants } => {
                Type::Enum {
                    name: name.clone(),
                    ty: Box::new(ty.clone()),
                    variants: variants.clone(),
                }
            },
            Value::Pointer { address: _, ty } => Type::Pointer(ty.clone()),
        }
    }
}

/// NOTICE: [`TypeToken`]-s can automaitcally be converted to certain types.
#[derive(Debug, Clone, Default, Eq, Hash, EnumTryAs, EnumDiscriminants)]
pub enum Type
{
    I64,
    F64,
    U64,

    I32,
    F32,
    U32,

    I16,
    F16,
    U16,

    U8,

    /// The `String` type is represented as a pointer, however the String value is represented as an array of i8s
    String,
    Boolean,

    #[default]
    Void,

    /// Automatic type casting is not implemented for enum variants due to it being ineffecient and difficult with the current codebase. (aka im too lazy)
    Enum
    {
        name: String,
        ty: Box<Type>,
        variants: OrdMap<String, Spanned<StatementVariant>>,
    },

    Struct
    {
        name: String,
        fields: OrdMap<String, Type>,
        attributes: Box<StructAttributes>,
    },

    Array
    {
        ty: Box<Type>,
        len: usize,
    },

    Pointer(Option<Box<Type>>),

    // This needs a recode -------------
    // This needs a recode -------------
    Trait
    {
        name: String,
        /// Includes the trait name
        /// ie: ["dep1", "module1", "trait1"]
        access_path: Vec<String>,
        functions: OrdMap<String, FunctionSignature>,
    },

    /// A TraitObject is basically a set of traits, I may remove them later and adopt traits better.
    /// This is only really used when checking generic argument's function calls.
    TraitObject(OrdSet<Vec<String>>),

    // This needs a recode -------------
    // This needs a recode -------------
    /// An unresolved type can be any of the custom types.
    Unresolved(String),

    /// This type can only be created by the compiler and is for making the compiler continue after encountering a type error.
    Placeholder,
}

impl From<CustomItem> for Type
{
    fn from(value: CustomItem) -> Self
    {
        match value {
            CustomItem::Struct(def) => {
                Self::Struct {
                    name: def.name,
                    fields: def.fields,
                    attributes: Box::new(def.attributes),
                }
            },
            CustomItem::Enum { name, ty, variants } => {
                Self::Enum {
                    name,
                    ty: Box::new(ty),
                    variants,
                }
            },
            CustomItem::Trait {
                name,
                access_path,
                functions,
            } => {
                Self::Trait {
                    name,
                    access_path,
                    functions,
                }
            },
        }
    }
}

impl PartialEq for Type
{
    fn eq(&self, other: &Self) -> bool
    {
        match (self, other) {
            (
                Self::Enum {
                    name: l0,
                    ty: l1,
                    variants: l2,
                },
                Self::Enum {
                    name: r0,
                    ty: r1,
                    variants: r2,
                },
            ) => l0 == r0 && l1 == r1 && l2 == r2,
            /*
                Ignore the attributes:
                The reason is that when parsing different states of the same type gets stored therefor a mismatch occurs when in reality the two structs are the same.
                TODO: Fix this, i could use smth like type ids and just check it from there.
            */
            (
                Self::Struct {
                    name: l0,
                    fields: l1,
                    ..
                },
                Self::Struct {
                    name: r0,
                    fields: r1,
                    ..
                },
            ) => l0 == r0 && l1 == r1,
            (Self::Array { ty: l0, len: l1 }, Self::Array { ty: r0, len: r1 }) => {
                l0 == r0 && l1 == r1
            },
            (Self::Pointer(l0), Self::Pointer(r0)) => l0 == r0,
            (
                Self::Trait {
                    name: l_name,
                    functions: l_functions,
                    access_path: l_access_path,
                },
                Self::Trait {
                    name: r_name,
                    functions: r_functions,
                    access_path: r_access_path,
                },
            ) => l_name == r_name && l_functions == r_functions && l_access_path == r_access_path,
            // Implement specific logic cmp for Traits
            (
                Self::Trait {
                    access_path: trait_name,
                    ..
                },
                Self::Struct { attributes, .. },
            ) => attributes.traits_implemented.contains(trait_name),
            (Self::TraitObject(implemented_traits), Self::Struct { attributes, .. }) => {
                // Check if all of the traits specified in the TraitObject are implemented by the struct
                implemented_traits
                    .iter()
                    .all(|impl_trait| attributes.traits_implemented.contains(impl_trait))
            },
            // A placeholder type equals every other type, so that type checking can assume the best case scenario for the represented type
            (Self::Placeholder, _) => true,
            _ => core::mem::discriminant(self) == core::mem::discriminant(other),
        }
    }

    fn ne(&self, other: &Self) -> bool
    {
        !self.eq(other)
    }
}

impl Type
{
    pub fn is_number(&self) -> bool
    {
        self.is_float() || self.is_int() || self.is_uint()
    }

    pub fn is_float(&self) -> bool
    {
        matches!(self, Self::F64 | Self::F32 | Self::F16)
    }

    pub fn is_int(&self) -> bool
    {
        matches!(self, Self::I64 | Self::I32 | Self::I16)
    }

    pub fn is_uint(&self) -> bool
    {
        matches!(self, Self::U64 | Self::U32 | Self::U16 | Self::U8)
    }

    /// Returns DWARF encoding for a type. For more complex types see: [`generate_debug_type_from_type_disc`].
    /// Reference arcticle: <https://dwarfstd.org/doc/DWARF5.pdf>
    pub fn get_dwarf_encoding(&self) -> u32
    {
        match self {
            Self::I64 | Self::I32 | Self::I16 => 5,
            Self::U64 | Self::U32 | Self::U16 | Self::U8 => 7,
            Self::F64 | Self::F32 | Self::F16 => 4,
            Self::Boolean => 2,
            Self::String => 12,
            Self::Struct { .. } => 13,
            Self::Pointer { .. } => 15,
            Self::Array { .. } => 1,
            Self::Enum { .. } => 4,
            _ => panic!("DWARF identifier requested on invalid type."),
        }
    }

    pub fn sizeof(&self) -> usize
    {
        match self {
            Self::I64 => std::mem::size_of::<i64>(),
            Self::F64 => std::mem::size_of::<f64>(),
            Self::U64 => std::mem::size_of::<u64>(),
            Self::I32 => std::mem::size_of::<i32>(),
            Self::F32 => std::mem::size_of::<f32>(),
            Self::U32 => std::mem::size_of::<u32>(),
            Self::I16 => std::mem::size_of::<i16>(),
            Self::F16 => std::mem::size_of::<f16>(),
            Self::U16 => std::mem::size_of::<u16>(),
            Self::U8 => std::mem::size_of::<u8>(),
            Self::String => std::mem::size_of::<String>(),
            Self::Boolean => std::mem::size_of::<bool>(),
            Self::Void => 0,
            Self::Struct { fields, .. } => fields.iter().map(|(_, ty)| ty.sizeof()).sum(),
            Self::Enum { ty, .. } => ty.sizeof(),
            Self::Array { ty, .. } => ty.sizeof(),
            Self::Pointer(_) => std::mem::size_of::<usize>(),
            Self::Trait { .. } => 0,
            Self::TraitObject { .. } => 0,
            Self::Unresolved(_) => panic!("[INTERNAL ERROR] Unresolved types do not have a size."),
            Self::Placeholder => panic!("[INTERNAL ERROR] Placeholder types do not have a size."),
        }
    }

    pub fn to_basic_type_enum<'a>(
        &self,
        ctx: &'a Context,
    ) -> anyhow::Result<Option<BasicTypeEnum<'a>>>
    {
        Ok(Some(match self {
            Type::I64 => ctx.i64_type().as_basic_type_enum(),
            Type::F64 => ctx.f64_type().as_basic_type_enum(),
            Type::U64 => ctx.i64_type().as_basic_type_enum(),
            Type::I32 => ctx.i32_type().as_basic_type_enum(),
            Type::F32 => ctx.f32_type().as_basic_type_enum(),
            Type::U32 => ctx.i32_type().as_basic_type_enum(),
            Type::I16 => ctx.i16_type().as_basic_type_enum(),
            Type::F16 => ctx.f16_type().as_basic_type_enum(),
            Type::U16 => ctx.i16_type().as_basic_type_enum(),
            Type::U8 => ctx.i8_type().as_basic_type_enum(),
            // The `String` type is represented as a pointer, however the String value is represented as an array of i8s
            Type::String => {
                ctx.ptr_type(DEFAULT_COMPILER_ADDRESS_SPACE_SIZE.into())
                    .as_basic_type_enum()
            },
            Type::Boolean => ctx.bool_type().as_basic_type_enum(),
            // Void types are represented as an empty struct as a placeholder, so that they can be represented in a basictypeenum
            Type::Void => return Ok(None),
            Type::Enum { ty, .. } => ty_to_llvm_ty(ctx, ty)?,
            Type::Struct { fields, .. } => {
                let mut field_types = Vec::new();

                for (_name, field) in fields.iter() {
                    field_types.push(ty_to_llvm_ty(ctx, field)?);
                }

                ctx.struct_type(&field_types, false).as_basic_type_enum()
            },
            Type::Array { ty, len } => {
                let ty = ty_to_llvm_ty(ctx, ty)?;

                ty.array_type(*len as u32).as_basic_type_enum()
            },
            Type::Pointer(_ty) => {
                ctx.ptr_type(DEFAULT_COMPILER_ADDRESS_SPACE_SIZE.into())
                    .as_basic_type_enum()
            },
            Type::Trait {
                name: _,
                access_path: _,
                functions: _,
            } => return Err(CodeGenError::InternalTypeNonRepresentable(self.clone()).into()),
            Type::Unresolved(str) => {
                return Err(CodeGenError::InternalUnresolvedType(str.to_string()).into());
            },
            Type::TraitObject(_ord_set) => {
                return Err(CodeGenError::InternalTypeNonRepresentable(self.clone()).into());
            },
            Type::Placeholder => {
                return Err(CodeGenError::InternalTypeNonRepresentable(self.clone()).into());
            },
        }))
    }

    /// Returns the inner type of an enum, if it is an enum.
    /// This function is made so that code can be shortened
    /// Be cautious when using this function to ensure correctness in the codebase.
    pub fn try_get_enum_inner(self) -> Self
    {
        if let Self::Enum { ty, .. } = self {
            return *ty;
        }

        self
    }

    pub fn into_value_default(&self) -> Value
    {
        match self {
            Self::I64 => Value::I64(0),
            Self::F64 => Value::F64(NotNan::new(0.0).unwrap()),
            Self::U64 => Value::U64(0),
            Self::I32 => Value::I32(0),
            Self::F32 => Value::F32(NotNan::new(0.0).unwrap()),
            Self::U32 => Value::U32(0),
            Self::I16 => Value::I16(0),
            Self::F16 => Value::F16(NotNan::new_f16(0.0).unwrap()),
            Self::U16 => Value::U16(0),
            Self::U8 => Value::U8(0),
            Self::String => Value::String(String::new()),
            Self::Boolean => Value::Boolean(false),
            Self::Void => Value::Void,
            Self::Struct { .. } => {
                unimplemented!("Cannot create a Custom type from a `TypeDiscriminant`.")
            },
            Self::Enum { .. } => {
                unimplemented!("Cannot create a Custom type from a `TypeDiscriminant`.")
            },
            Self::Array { ty, len } => {
                Value::Array {
                    ty: ty.clone(),
                    len: *len,
                }
            },
            Self::Pointer(_) => {
                Value::Pointer {
                    address: 0,
                    ty: None,
                }
            },
            Self::Trait { .. } => {
                unimplemented!("Cannot create a Custom type from a `TypeDiscriminant`.")
            },
            Self::TraitObject { .. } => {
                unimplemented!("Cannot create a Custom type from a `TypeDiscriminant`.")
            },
            Self::Unresolved(_) => {
                unimplemented!("Unresolved types must be modified before codegen.")
            },
            Self::Placeholder => {
                unimplemented!("Codegen cannot begin with placeholder types in code.")
            },
        }
    }

    pub fn has_member<'a>(&'a self, ident: &str) -> Option<MemberType<'a>>
    {
        match self {
            Type::Struct {
                name: _,
                fields,
                attributes,
            } => {
                attributes
                    .impl_fn_list
                    .get(ident)
                    .map(|(s, _)| MemberType::Function(s))
                    .or(fields.get(ident).map(MemberType::Field))
            },
            Type::Trait {
                name: _,
                access_path: _,
                functions,
            } => functions.get(ident).map(MemberType::Function),
            Type::TraitObject(_ord_set) => todo!(),

            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, EnumTryAs, EnumDiscriminants)]
pub enum MemberType<'a>
{
    Field(&'a Type),
    Function(&'a FunctionSignature),
}

impl Display for Type
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        f.write_str(&match self {
            Type::I64 => "I64".to_string(),
            Type::F64 => "F64".to_string(),
            Type::U64 => "U64".to_string(),
            Type::I16 => "I16".to_string(),
            Type::F16 => "F16".to_string(),
            Type::U16 => "U16".to_string(),
            Type::I32 => "I32".to_string(),
            Type::F32 => "F32".to_string(),
            Type::U32 => "U32".to_string(),
            Type::U8 => "U8".to_string(),
            Type::String => "String".to_string(),
            Type::Boolean => "Boolean".to_string(),
            Type::Void => "Void".to_string(),
            Type::Struct { name, .. } => format!("Struct({name})"),
            Type::Array { ty, len } => {
                format!("Array(ty: {ty}, len:{len})")
            },
            Type::Pointer(inner_ty) => format!("Ptr<{:?}>", inner_ty),
            Type::Enum { ty, .. } => format!("Enum<{ty}>"),
            Type::Trait {
                functions: inner_type,
                name: _,
                access_path: trait_name,
            } => format!("Trait({trait_name:?})<{inner_type:#?}>"),
            Type::TraitObject(implemented_traits) => {
                format!("TraitObject({implemented_traits:#?})")
            },
            Type::Unresolved(ident) => format!("Unresolved({ident})"),
            Type::Placeholder => "Placeholder".to_string(),
        })
    }
}

/// If None is passed in as a destination type try to guess the value of the literal.
/// That means that we want to cast the value produced by the function to a pre-determined Type.
pub fn unparsed_const_to_typed_literal_unsafe(
    raw_string: &str,
    dest_type: Option<Type>,
) -> Result<Value, ParserError>
{
    let val = match dest_type.clone() {
        Some(Type::I64) => {
            Value::I64(raw_string.parse::<i64>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::F64) => {
            Value::F64(NotNan(raw_string.parse::<f64>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?))
        },
        Some(Type::U64) => {
            Value::U64(raw_string.parse::<u64>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::I16) => {
            Value::I16(raw_string.parse::<i16>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::F16) => {
            Value::F16(NotNan(raw_string.parse::<f16>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?))
        },
        Some(Type::U16) => {
            Value::U16(raw_string.parse::<u16>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::I32) => {
            Value::I32(raw_string.parse::<i32>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::F32) => {
            Value::F32(NotNan(raw_string.parse::<f32>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?))
        },
        Some(Type::U32) => {
            Value::U32(raw_string.parse::<u32>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::U8) => {
            Value::U8(raw_string.parse::<u8>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::String) => {
            return Err(ParserError::InvalidTypeCast(
                raw_string.to_string(),
                Box::new(Type::String),
            ));
        },
        Some(Type::Boolean) => {
            Value::Boolean(raw_string.parse::<bool>().map_err(|_| {
                ParserError::InvalidTypeCast(raw_string.to_string(), Box::new(dest_type.unwrap()))
            })?)
        },
        Some(Type::Void) => Value::Void,
        Some(Type::Struct {
            name,
            fields,
            attributes,
        }) => {
            return Err(ParserError::InvalidTypeCast(
                raw_string.to_string(),
                Box::new(Type::Struct {
                    name,
                    fields,
                    attributes,
                }),
            ));
        },
        Some(Type::Array { ty, len }) => {
            return Err(ParserError::InvalidTypeCast(
                raw_string.to_string(),
                Box::new(Type::Array { ty, len }),
            ));
        },
        Some(Type::Pointer(ref ptr_ty)) => {
            Value::Pointer {
                address: raw_string.parse::<usize>().map_err(|_| {
                    ParserError::InvalidTypeCast(
                        raw_string.to_string(),
                        Box::new(dest_type.unwrap()),
                    )
                })?,
                ty: ptr_ty.clone(),
            }
        },
        Some(Type::Enum { name, ty, variants }) => {
            return Err(ParserError::InvalidTypeCast(
                raw_string.to_string(),
                Box::new(Type::Enum { name, ty, variants }),
            ));
        },
        Some(Type::Trait {
            functions,
            access_path,
            name,
        }) => {
            return Err(ParserError::InvalidTypeCast(
                raw_string.to_string(),
                Box::new(Type::Trait {
                    functions,
                    access_path,
                    name,
                }),
            ));
        },
        Some(Type::TraitObject(implemented_traits)) => {
            return Err(ParserError::InvalidTypeCast(
                raw_string.to_string(),
                Box::new(Type::TraitObject(implemented_traits)),
            ));
        },
        Some(Type::Unresolved(_)) | Some(Type::Placeholder) => {
            return Err(ParserError::InvalidTypeCast(
                raw_string.to_string(),
                Box::new(dest_type.unwrap()),
            ));
        },
        None => {
            let negative_flag = raw_string.get(0..1) == Some("-");
            let float_flag = raw_string.as_bytes().contains(&b'.');

            if raw_string == "true" {
                Value::Boolean(true)
            }
            else if raw_string == "false" {
                Value::Boolean(false)
            }
            else if float_flag {
                Value::F64(NotNan(raw_string.parse::<f64>().map_err(|_| {
                    ParserError::InvalidTypeCast(
                        raw_string.to_string(),
                        Box::new(dest_type.unwrap()),
                    )
                })?))
            }
            else if negative_flag {
                Value::I64(raw_string.parse::<i64>().map_err(|_| {
                    ParserError::InvalidTypeCast(
                        raw_string.to_string(),
                        Box::new(dest_type.unwrap()),
                    )
                })?)
            }
            else {
                Value::U64(raw_string.parse::<u64>().map_err(|_| {
                    ParserError::InvalidTypeCast(
                        raw_string.to_string(),
                        Box::new(dest_type.unwrap()),
                    )
                })?)
            }
        },
    };
    Ok(val)
}

/// This custom wrapper type is for implementing [`Hash`] for [`IndexMap`].
/// The type implements its own custom [`PartialEq`] in which the order of the items matter. Therefor, two maps with the same items with a different order will not be equal.
#[derive(Debug, Clone)]
pub struct OrdMap<K, V>(IndexMap<K, V>);

impl<K, V> Deref for OrdMap<K, V>
{
    type Target = IndexMap<K, V>;

    fn deref(&self) -> &Self::Target
    {
        &self.0
    }
}

impl<K, V> Default for OrdMap<K, V>
{
    fn default() -> Self
    {
        Self(IndexMap::default())
    }
}

impl<K, V> DerefMut for OrdMap<K, V>
{
    fn deref_mut(&mut self) -> &mut Self::Target
    {
        &mut self.0
    }
}

/// Implement PartialEq for the wrapper type so that it can be used in the hash implementation later.
impl<K: PartialEq + Hash, V: PartialEq> PartialEq for OrdMap<K, V>
{
    fn eq(&self, other: &Self) -> bool
    {
        self.iter()
            .enumerate()
            .all(|(idx, (k, v))| other.get_index(idx) == Some((k, v)))
            && other
                .iter()
                .enumerate()
                .all(|(idx, (k, v))| self.get_index(idx) == Some((k, v)))
    }
}

/// Implement hashing for the wrapper type.
impl<K: Hash, V: Hash> Hash for OrdMap<K, V>
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H)
    {
        for (k, v) in &self.0 {
            k.hash(state);
            v.hash(state);
        }
    }
}

impl<K: PartialEq + Hash, V: PartialEq> Eq for OrdMap<K, V> {}

impl<K, V> OrdMap<K, V>
{
    pub fn new() -> Self
    {
        OrdMap(IndexMap::new())
    }
}

impl<K: Hash + Eq + Clone, V: Clone> OrdMap<K, V>
{
    pub fn extend_clone(&self, rhs: Self) -> Self
    {
        let mut self_clone = self.clone();

        self_clone.extend(rhs.iter().map(|(k, v)| (k.clone(), v.clone())));

        self_clone
    }
}

impl<K, V> From<IndexMap<K, V>> for OrdMap<K, V>
{
    fn from(value: IndexMap<K, V>) -> Self
    {
        Self(value)
    }
}

#[derive(Debug, Clone)]
pub struct OrdSet<T>(IndexSet<T>);

impl<T> Deref for OrdSet<T>
{
    type Target = IndexSet<T>;

    fn deref(&self) -> &Self::Target
    {
        &self.0
    }
}

impl<T> DerefMut for OrdSet<T>
{
    fn deref_mut(&mut self) -> &mut Self::Target
    {
        &mut self.0
    }
}

impl<T: Eq> PartialEq for OrdSet<T>
{
    fn eq(&self, other: &Self) -> bool
    {
        if self.0.len() != other.0.len() {
            return false;
        }

        self.0.iter().zip(other.0.iter()).all(|(a, b)| a == b)
    }
}

/// Blanket implementation of the `Eq` trait.
impl<T: Eq> Eq for OrdSet<T> {}

impl<T> Default for OrdSet<T>
{
    fn default() -> Self
    {
        Self(IndexSet::default())
    }
}

impl<T: Hash> Hash for OrdSet<T>
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H)
    {
        for elem in self.0.iter() {
            elem.hash(state);
        }
    }
}

impl<T: Hash + Eq + Clone> OrdSet<T>
{
    pub fn new() -> Self
    {
        Self::default()
    }

    pub fn wrap(inner: IndexSet<T>) -> Self
    {
        Self(inner)
    }

    pub fn from_vec(vec: Vec<T>) -> Self
    {
        let mut set = Self::new();

        vec.iter().for_each(|item| {
            set.0.insert(item.clone());
        });

        set
    }
}

pub fn ty_to_llvm_ty<'ctx>(ctx: &'ctx Context, ty: &Type) -> anyhow::Result<BasicTypeEnum<'ctx>>
{
    Ok(match ty {
        Type::I64 => ctx.i64_type().as_basic_type_enum(),
        Type::F64 => ctx.f64_type().as_basic_type_enum(),
        Type::U64 => ctx.i64_type().as_basic_type_enum(),
        Type::I32 => ctx.i32_type().as_basic_type_enum(),
        Type::F32 => ctx.f32_type().as_basic_type_enum(),
        Type::U32 => ctx.i32_type().as_basic_type_enum(),
        Type::I16 => ctx.i16_type().as_basic_type_enum(),
        Type::F16 => ctx.f16_type().as_basic_type_enum(),
        Type::U16 => ctx.i16_type().as_basic_type_enum(),
        Type::U8 => ctx.i8_type().as_basic_type_enum(),
        // The `String` type is represented as a pointer, however the String value is represented as an array of i8s
        Type::String => {
            ctx.ptr_type(DEFAULT_COMPILER_ADDRESS_SPACE_SIZE.into())
                .as_basic_type_enum()
        },
        Type::Boolean => ctx.bool_type().as_basic_type_enum(),
        // Void types are represented as an empty struct as a placeholder, so that they can be represented in a basictypeenum
        Type::Void => ctx.struct_type(&[], false).as_basic_type_enum(),
        Type::Enum { ty, .. } => ty_to_llvm_ty(ctx, ty)?,
        Type::Struct { fields, .. } => {
            let mut field_types = Vec::new();

            for (_name, field) in fields.iter() {
                field_types.push(ty_to_llvm_ty(ctx, field)?);
            }

            ctx.struct_type(&field_types, false).as_basic_type_enum()
        },
        Type::Array { ty, len } => {
            let ty = ty_to_llvm_ty(ctx, ty)?;

            ty.array_type(*len as u32).as_basic_type_enum()
        },
        Type::Pointer(_ty) => {
            ctx.ptr_type(DEFAULT_COMPILER_ADDRESS_SPACE_SIZE.into())
                .as_basic_type_enum()
        },
        Type::Trait {
            name: _,
            access_path: _,
            functions: _,
        } => return Err(CodeGenError::InternalTypeNonRepresentable(ty.clone()).into()),
        Type::Unresolved(str) => {
            return Err(CodeGenError::InternalUnresolvedType(str.to_string()).into());
        },
        Type::TraitObject(_ord_set) => {
            return Err(CodeGenError::InternalTypeNonRepresentable(ty.clone()).into());
        },
        Type::Placeholder => {
            return Err(CodeGenError::InternalTypeNonRepresentable(ty.clone()).into());
        },
    })
}
