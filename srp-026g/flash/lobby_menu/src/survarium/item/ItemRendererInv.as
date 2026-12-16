package survarium.item
{
   import flash.display.MovieClip;
   import flash.display.DisplayObject;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import survarium.constants.Colors;
   import survarium.controls.FixedText;
   import survarium.controls.InventoryList;
   import survarium.controls.ItemRendererBase;
   import survarium.controls.LabelCost;
   import survarium.core.Icon;
   import survarium.data.ItemData;
   import survarium.upgrade.ReticlePreview;
   import survarium.upgrade.UpgradeWindow;
   import survarium.constants.ItemPlace;
   import survarium.constants.ItemRank;
   import survarium.constants.RendererState;
   import survarium.constants.SuperCategory;
   
   public class ItemRendererInv extends ItemRendererBase
   {
      
      public var textName:FixedText;
      
      public var brokenIcon:MovieClip;
      
      protected var _scopeBadge:Icon;
      
      public var paintedIcon:MovieClip;
      
      public var textLevel:TextField;
      
      public var textFieldInfo:TextField;
      
      public var textFieldCount:TextField;
      
      public var sellerIcon:MovieClip;
      
      public var labelCost:LabelCost;
      
      public var damageIndicator:MovieClip;
      
      public var bundleBackground:MovieClip;
      
      public var bottomBackground:MovieClip;
      
      public var equippedSprite:MovieClip;
      
      public var equippedBorder:MovieClip;
      
      // A shop entry of an item the account owns (shop-owned-mark.md, the owner's of 2026-11-01): a
      // green check mark on a dark square at the top-right corner, where an owned tile shows its
      // equipped mark. The level (top-left) and the price (bottom) stay as they are.
      protected var _ownedMark:Shape;

      private static const OWNED_X:Number = 158;

      private static const OWNED_Y:Number = 6;

      private static const OWNED_SIZE:Number = 18;

      // An owned weapon's or armour's rename icon (item-names.md): the profiles' own (BtnRenameProfile, its art
      // and its look: half seen, whole while the tile is pointed at), at the name bar's right end.
      // The tile takes the clicks itself (InventoryItem: its children get no mouse), by renameHit.
      protected var _rename:Sprite;

      // the name bar (textName's background, 176 x 23 at 1, 100): the icon's right end and middle
      private static const RENAME_RIGHT:Number = 175;

      private static const RENAME_MIDDLE:Number = 111.5;

      private static const RENAME_HEIGHT:Number = 21;

      public function ItemRendererInv()
      {
         super();
      }

      protected function updateOwnedMark(show:Boolean) : void
      {
         if(!show)
         {
            if(this._ownedMark)
            {
               this._ownedMark.visible = false;
            }
            return;
         }
         if(!this._ownedMark)
         {
            this._ownedMark = new Shape();
            this._ownedMark.graphics.beginFill(0,0.6);
            this._ownedMark.graphics.drawRect(0,0,OWNED_SIZE,OWNED_SIZE);
            this._ownedMark.graphics.endFill();
            this._ownedMark.graphics.lineStyle(2.5,Colors.GREEN);
            this._ownedMark.graphics.moveTo(4,9.5);
            this._ownedMark.graphics.lineTo(7.5,13);
            this._ownedMark.graphics.lineTo(14,5);
            this._ownedMark.x = OWNED_X;
            this._ownedMark.y = OWNED_Y;
            addChild(this._ownedMark);
         }
         this._ownedMark.visible = true;
      }
      
      protected function updateRename(show:Boolean) : void
      {
         if(this._rename == null)
         {
            if(!show)
            {
               return;
            }
            var button:DisplayObject = new BtnRenameProfile();
            this._rename = new Sprite();
            this._rename.addChild(button);
            this._rename.mouseEnabled = false;
            this._rename.mouseChildren = false;
            var bounds:Rectangle = button.getBounds(this._rename);
            // its own size, as the profiles show it; smaller only when it would not fit the bar
            if(bounds.height > RENAME_HEIGHT)
            {
               button.scaleX = button.scaleY = RENAME_HEIGHT / bounds.height;
               bounds = button.getBounds(this._rename);
            }
            button.x -= bounds.right;
            button.y -= bounds.top + bounds.height / 2;
            this._rename.x = RENAME_RIGHT;
            this._rename.y = RENAME_MIDDLE;
            this._rename.alpha = 0.5;
            addChild(this._rename);
         }
         this._rename.visible = show;
      }

      // The rename icon (null before an owned weapon was drawn): the harness's.
      public function get renameIcon() : Sprite
      {
         return this._rename;
      }

      // Whether a point of the stage is on the rename icon shown.
      public function renameHit(stageX:Number, stageY:Number) : Boolean
      {
         return this._rename != null && this._rename.visible && this._rename.getBounds(stage).contains(stageX,stageY);
      }

      protected function updateScopeBadge(item:ItemData, show:Boolean) : void
      {
         var scope:Object = null;
         if(Boolean(this._scopeBadge) && Boolean(this._scopeBadge.parent))
         {
            this._scopeBadge.parent.removeChild(this._scopeBadge);
         }
         this._scopeBadge = null;
         if(!show || !item.isWeapon)
         {
            return;
         }
         scope = UpgradeWindow.attachedScope(item);
         if(!scope || !scope.icon)
         {
            return;
         }
         this._scopeBadge = (scope.icon as Icon).clone();
         this._scopeBadge.scaleX = 0.4;
         this._scopeBadge.scaleY = 0.4;
         this._scopeBadge.x = this.paintedIcon.x + this.paintedIcon.width - this._scopeBadge.width;
         this._scopeBadge.y = this.paintedIcon.y + this.paintedIcon.height - this._scopeBadge.height;
         this._scopeBadge.mouseEnabled = false;
         this._scopeBadge.mouseChildren = false;
         addChild(this._scopeBadge);
         this.paintedIcon.visible = false;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
      }
      
      override protected function draw() : void
      {
         super.draw();
      }
      
      override public function updateState(itemState:uint = RendererState.ACTIVE) : void
      {
         var contentAlpha:Number = itemState == RendererState.ACTIVE ? 1 : 0.6;
         if(iconRenderer)
         {
            iconRenderer.alpha = itemState == RendererState.LOCKED ? 0.6 : 1;
         }
         this.textName.alpha = contentAlpha;
         this.brokenIcon.alpha = contentAlpha;
         this.paintedIcon.alpha = contentAlpha;
         this.textLevel.alpha = contentAlpha;
         this.textFieldInfo.alpha = contentAlpha;
         this.textFieldCount.alpha = contentAlpha;
         this.sellerIcon.alpha = contentAlpha;
         this.labelCost.alpha = contentAlpha;
         this.damageIndicator.alpha = contentAlpha;
         this.equippedSprite.alpha = contentAlpha;
         this.equippedBorder.alpha = contentAlpha;
         if(this._loadoutBadge)
         {
            this._loadoutBadge.alpha = contentAlpha;
         }
         if(this._ownedMark)
         {
            this._ownedMark.alpha = contentAlpha;
         }
         if(this._rename)
         {
            this._rename.alpha = itemState == RendererState.ACTIVE ? 1 : 0.5;
         }
      }
      
      override protected function cleanData() : void
      {
         super.cleanData();
         ReticlePreview.badge(this,null,0,0,0);
      }

      override protected function updateData() : void
      {
         var nameColor:uint = 0;
         var isShopRow:Boolean = false;
         var item:ItemData = _data as ItemData;
         super.updateData();
         var isStack:Boolean = item.isStack;
         var isShopItem:Boolean = item.descriptor == ItemPlace.SHOP || item.descriptor == ItemPlace.BUNDLE;
         var isOwnedItem:Boolean = !isStack && !isShopItem;
         // Above the name, opposite the loadout numerals. Shop offers have no saved choice.
         ReticlePreview.badge(this,isOwnedItem ? item.reticle : null,155,76,36);
         this.bundleBackground.visible = item.fromBundle;
         this.textName.fittedText = item.name;
         if(Boolean(item.rank))
         {
            if(item.rank == ItemRank.ONE)
            {
               nameColor = Colors.RANK_1;
            }
            else if(_data.rank == ItemRank.TWO)
            {
               nameColor = Colors.RANK_2;
            }
            else
            {
               nameColor = Colors.RANK_3;
            }
         }
         else
         {
            nameColor = Colors.LIGHT_GRAY;
         }
         // Skhid: a premium copy's name is its own colour, whatever its rank; gold is three rolled
         // bonuses (golden_weapons.md, premium_armour.md)
         if(ItemFactory.isGolden(item.dictId))
         {
            nameColor = Colors.PREMIUM;
         }
         this.textName.textField.textColor = nameColor;
         this.textLevel.text = item.equipmentLevel.toString();
         this.textLevel.visible = item.equipmentLevel > 0 && item.superCategory != SuperCategory.UPGRADES;
         this.sellerIcon.visible = Boolean(item.sellerIcon);
         if(Boolean(this.sellerIcon.numChildren))
         {
            this.sellerIcon.removeChildAt(0);
         }
         if(Boolean(item.sellerIcon))
         {
            this.sellerIcon.addChild(item.sellerIcon);
         }
         this.textLevel.x = Boolean(this.sellerIcon.numChildren) ? 24 : this.sellerIcon.x;
         trace("IRV::updateData",item.name,item.isStack,item.value,"shop:",isShopItem,this.equippedSprite,this.equippedBorder,"|",item.itemLevel,this.textLevel.text);
         if(isOwnedItem)
         {
            this.textFieldInfo.visible = MainScene.showDebugInfo;
            if(this.textFieldInfo.visible)
            {
               this.textFieldInfo.text = item.itemId.toString();
            }
            this.equippedSprite.visible = item.equipped;
            this.equippedBorder.visible = item.equipped;
            this.brokenIcon.visible = false;
            this.paintedIcon.visible = Boolean(item.upgrades) && item.upgrades.length > 0;
            this.updateScopeBadge(item,true);
            this.updateLoadoutBadge(item.itemId,true,this.textFieldCount,this.textFieldInfo);
            this.updateRename(ItemNames.renamable(item) && item.descriptor == ItemPlace.INVENTORY && item.itemId > 0);
            // No damage bar or broken icon: items never wear (no repair, the owner 2026-11-08).
            this.damageIndicator.visible = false;
         }
         else
         {
            this.textFieldInfo.visible = false;
            this.equippedSprite.visible = false;
            this.equippedBorder.visible = false;
            this.brokenIcon.visible = false;
            this.paintedIcon.visible = false;
            this.updateScopeBadge(item,false);
            this.updateLoadoutBadge(item.itemId,isStack && !isShopItem,this.textFieldCount,this.textFieldInfo);
            this.updateRename(false);
            this.damageIndicator.visible = false;
         }
         if(isShopItem)
         {
            this.labelCost.visible = true;
            this.labelCost.textField.textColor = Colors.PRICE_REG;
            this.labelCost.cost = item.cost;
         }
         else
         {
            this.labelCost.visible = false;
         }
         // A bundle's id is not an item's: only the shop's items.
         this.updateOwnedMark(item.descriptor == ItemPlace.SHOP && InventoryList.owned(item.dictId));
         if(isStack && !isShopItem)
         {
            this.textFieldCount.visible = true;
            this.textFieldCount.text = "x" + item.value;
         }
         else
         {
            this.textFieldCount.visible = false;
         }
         if(Boolean(this.bottomBackground))
         {
            isShopRow = _data.descriptor == ItemPlace.SHOP || _data.descriptor == ItemPlace.BUNDLE;
            this.bottomBackground.height = isShopRow ? 54 : 34;
            this.bottomBackground.y = isShopRow ? 75 : 95;
         }
      }
   }
}

