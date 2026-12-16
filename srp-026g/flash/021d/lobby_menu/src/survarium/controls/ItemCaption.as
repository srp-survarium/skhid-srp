package survarium.controls
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import survarium.data.ItemData;
   import survarium.constants.ItemPlace;
   import survarium.constants.Colors;
   import survarium.constants.ItemRank;
   import survarium.data.ItemDescriptor;

   public class ItemCaption
   {
      // The faction mark and name share the first line. Only rolled
      // modifiers get a star. Fixed properties come from the catalogue.
      public static function draw(item:ItemData, title:FixedText, seller:MovieClip, level:TextField,
                                  stars:MovieClip, editing:Boolean = false) : void
      {
         level.visible = false;
         title.x = seller.numChildren ? 24 : 4;
         // Upgrade results carry rank even before a fresh modifier list
         // arrives. Never count catalogue rarity or built-in properties.
         var catalogue:ItemDescriptor = ItemDescriptor.getItemDescriptor("InventoryItems");
         var baseRank:int = catalogue ? int(catalogue.getItemDescription(item.dictId).rarity_level) : 0;
         var rolled:int = (item.modifiers ? item.modifiers.length : 0) -
                          (item.modifiersDefault ? item.modifiersDefault.length : 0);
         var n:int = Math.max(rolled,item.rank - baseRank);
         stars.visible = n > 0 && item.descriptor < ItemPlace.SHOP;
         stars.mouseEnabled = stars.mouseChildren = false;
         // Measure against the space before the pencil. Preserve the glyph
         // proportions and let FixedText scroll only exceptionally long names.
         var span:int = (editing ? 151 : 174) - title.x;
         title.fitCaption(item.name,span);
         // Keep the existing special-item colour. Ordinary items share
         // the rank palette of the inventory, shop and equipment renderers.
         if(title.textField.textColor != Colors.PREMIUM && stars.visible)
            title.textField.textColor = n >= ItemRank.MAX ? Colors.RANK_3 :
               n == ItemRank.TWO ? Colors.RANK_2 : Colors.RANK_1;
         stars.x = 157;
         stars.y = 108;
         // The 0.21 rank clip has five colours in this order:
         // grey, blue, green, purple, gold. Our three ranks skip grey and purple.
         stars.gotoAndStop(!stars.visible ? 1 : n >= ItemRank.MAX ? 5 : n == ItemRank.TWO ? 3 : 2);
      }
   }
}
