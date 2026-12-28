// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The open documents. Each has a design with a tree, a history and a window of its own, and one of them is in front.

use crate::base::{class, numbers};
use crate::collection::pick;
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{App, BASE, Base, Collection, Design, Error, Give, Item, Object, Product, Result, Take, Value};

/// What Fusion calls a document that was never saved.
const NEW: &str = "Untitled";

class!(Documents: Base, DOCUMENTS);

pub static DOCUMENTS: Class = table!(
    core,
    "Documents",
    Some(&BASE),
    &[
        call("add", &["documentType", "visible?", "options?"], |o, a| {
            Documents::of(o).add(a.at(0)?, a.or(1, true)?, a.option::<NamedValues>(2)?.as_ref()).give()
        }),
        get("count", |o| Documents::of(o).count().give()),
        call("item", &["index"], |o, a| Documents::of(o).at(a.at(0)?).give()),
    ],
);

/// In the order in which they were opened.
impl Collection for Documents {
    type Part = Document;

    fn count(&self) -> Result<usize> {
        Ok(self.app()?.documents().len())
    }

    fn item(&self, index: usize) -> Result<Document> {
        let open: Vec<Document> = self.app()?.documents().iter().map(Document::seen_from).collect();
        pick(&open, index)
    }
}

impl Documents {
    /// Opens an empty document and brings it to the front. A design is the only kind that Fusion's functions can open.
    pub fn add(&self, _document_type: DocumentTypes, visible: bool, options: Option<&NamedValues>) -> Result<Document> {
        if !visible {
            return Err(Error::argument("Documents.add: Fusion can only open a document that is shown"));
        }
        if options.is_some() {
            return Err(self.missing("Documents.add with options", "fusion"));
        }
        Ok(Document::seen_from(&self.app()?.add_document()))
    }
}

class!(NamedValues: Base, NAMED_VALUES);

pub static NAMED_VALUES: Class = table!(core, "NamedValues", Some(&BASE), &[]);

class!(Document: Base, DOCUMENT);

pub static DOCUMENT: Class = table!(
    core,
    "Document",
    Some(&BASE),
    &[
        call("activate", &[], |o, _| Document::of(o).activate().give()),
        call("close", &["saveChanges"], |o, a| Document::of(o).close(a.at(0)?).give()),
        get("isSaved", |o| Document::of(o).is_saved().give()),
        get_set("name", |o| Document::of(o).name().give(), |o, a| Document::of(o).set_name(&a.at::<String>(0)?)),
        get("products", |o| Document::of(o).products().give()),
        call("save", &["description"], |o, a| Document::of(o).save(&a.at::<String>(0)?).give())
    ],
);

impl Document {
    fn seen_from(app: &App) -> Document {
        Document::wrap(Base::new::<Document>(app, Item::Design))
    }

    /// "Untitled" until somebody gives it another name.
    pub fn name(&self) -> Result<String> {
        let app = self.app()?;
        let name = app.read(|session| Ok(session.document.clone()))?;
        if name == NEW && app.has_several_documents() {
            app.change(|session| {
                session.report.assume("every document that was never saved is called Untitled");
                Ok(())
            })?;
        }
        Ok(name)
    }

    /// Allowed as long as the document was not saved, which it never is here. So says Fusion's own description; there
    /// were builds in which it refused all the same.
    pub fn set_name(&self, name: &str) -> Result<()> {
        self.app()?.change(|session| {
            session.document = String::from(name);
            Ok(())
        })
    }

    /// Brings it to the front.
    pub fn activate(&self) -> Result<bool> {
        self.app()?.activate()?;
        Ok(true)
    }

    /// Closes it without saving. Then nothing in it is valid any more, and whoever asks for something gets an error. Fusion
    /// opens an empty document in place of the last one.
    pub fn close(&self, save_changes: bool) -> Result<bool> {
        if save_changes {
            return Err(self.missing("Document.close with saving", "fusion"));
        }
        let app = self.app()?;
        let was_in_front = app.is_same_document(&app.active());
        app.close()?;
        if was_in_front && app.documents().len() > 1 {
            app.active().change(|session| {
                session.report.assume("when a document is closed, the one that was in front before it comes back");
                Ok(())
            })?;
        }
        Ok(true)
    }

    /// A build never saves the document.
    pub fn is_saved(&self) -> Result<bool> {
        Ok(false)
    }

    /// Fusion wants `saveAs` the first time, and this document is always new.
    pub fn save(&self, _description: &str) -> Result<bool> {
        Err(Error::refused("a document that was never saved has to be saved with Document.saveAs first"))
    }

    /// What the document holds: its design.
    pub fn products(&self) -> Result<Products> {
        self.same()
    }
}

numbers!(
    DocumentTypes, DOCUMENT_TYPES, core {
        FusionDesignDocumentType = 0,
    }
);

class!(Products: Base, PRODUCTS);

pub static PRODUCTS: Class = table!(
    core,
    "Products",
    Some(&BASE),
    &[call("itemByProductType", &["productType"], |o, a| {
        Products::of(o).item_by_product_type(&a.at::<String>(0)?).give()
    })],
);

impl Products {
    /// `DesignProductType` gives the design. There is no other product here.
    pub fn item_by_product_type(&self, product_type: &str) -> Result<Option<Product>> {
        Ok(match product_type {
            "DesignProductType" => Some(Product::of(self.same::<Design>()?.base())),
            _ => None,
        })
    }
}
