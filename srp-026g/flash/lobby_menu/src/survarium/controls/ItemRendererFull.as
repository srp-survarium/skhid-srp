package survarium.controls
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import survarium.constants.Colors;
   import survarium.item.ItemFactory;
   import survarium.data.ItemData;
   import survarium.constants.ItemRank;
   import survarium.constants.RendererState;
   
   public class ItemRendererFull extends ItemRendererBase
   {
      
      public var textName:FixedText;
      
      public var textLevel:TextField;
      
      public var textFieldInfo:TextField;
      
      public var sellerIcon:MovieClip;
      
      public var damageIndicator:MovieClip;
      
      public var brokenIcon:MovieClip;
      
      public var paintedIcon:MovieClip;
      
      public var bundleBackground:MovieClip;
      
      // The loadouts' badge (ItemRendererBase.updateLoadoutBadge) on this tile: set by the
      // craft window for its two slots, which hold owned items; the other windows' tiles
      // (the paper doll, repair, reroll) stay as they were.
      public var showLoadouts:Boolean = false;
      
      public function ItemRendererFull()
      {
         super();
      }
      
      override public function updateState(state:uint = RendererState.ACTIVE) : void
      {
         var contentAlpha:Number = state == RendererState.ACTIVE ? 1 : 0.6;
         if(iconRenderer)
         {
            iconRenderer.alpha = state == RendererState.LOCKED ? 0.6 : 1;
         }
         this.textName.alpha = contentAlpha;
         this.textLevel.alpha = contentAlpha;
         this.textFieldInfo.alpha = contentAlpha;
         this.sellerIcon.alpha = contentAlpha;
         this.damageIndicator.alpha = contentAlpha;
         this.brokenIcon.alpha = contentAlpha;
         this.paintedIcon.alpha = contentAlpha;
         if(this._loadoutBadge)
         {
            this._loadoutBadge.alpha = contentAlpha;
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
      }
      
      override protected function draw() : void
      {
         super.draw();
      }
      
      override protected function updateData() : void
      {
         var item:ItemData = _data as ItemData;
         var nameColor:uint;
         super.updateData();
         // No damage bar or broken icon: items never wear (no repair, the owner 2026-11-08).
         this.damageIndicator.visible = false;
         this.brokenIcon.visible = false;
         if(this.bundleBackground)
         {
            this.bundleBackground.visible = item.fromBundle;
         }
         this.textFieldInfo.visible = MainScene.showDebugInfo;
         if(this.textFieldInfo.visible)
         {
            this.textFieldInfo.text = item.itemId.toString();
         }
         trace("IRF::updateData",item.name,item.isStack,item.value);
         this.textName.text = item.name;
         if(item.rank)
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
         this.textLevel.visible = item.equipmentLevel > 0;
         this.sellerIcon.visible = Boolean(item.sellerIcon);
         if(this.sellerIcon.numChildren)
         {
            this.sellerIcon.removeChildAt(0);
         }
         if(item.sellerIcon)
         {
            this.sellerIcon.addChild(item.sellerIcon);
         }
         this.textLevel.x = this.sellerIcon.numChildren ? 24 : this.sellerIcon.x;
         this.paintedIcon.visible = item.upgrades && item.upgrades.length > 0;
         // The info field is the count's font and size (CalibriBold 14), as the inventory's.
         this.updateLoadoutBadge(item.itemId,this.showLoadouts && !item.isStack,this.textFieldInfo,this.textFieldInfo);
      }
   }
}

