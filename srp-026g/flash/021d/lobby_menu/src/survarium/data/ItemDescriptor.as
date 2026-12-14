package survarium.data
{
   import flash.external.*;
   import flash.utils.Dictionary;
   
   public class ItemDescriptor
   {
      
      protected static var _descriptors:Object = new Object();
      
      protected var _itemDescriptors:Dictionary;
      
      protected var _inventoryItems:Array;
      
      protected var _inventoryItemsDict:Dictionary;
      
      protected var _descriptorName:String;
      
      public function ItemDescriptor(param1:String)
      {
         super();
         this._descriptorName = param1;
         _descriptors[this._descriptorName] = this;
      }
      
      public static function getItemDescriptor(param1:String) : ItemDescriptor
      {
         return _descriptors[param1];
      }
      
      public function setItemsDictionary(param1:Array) : void
      {
         if(param1 == null)
         {
            return;
         }
         this._itemDescriptors = new Dictionary();
         var _loc2_:uint = 0;
         while(_loc2_ < param1.length)
         {
            if(Boolean(param1[_loc2_].is_stack) && param1[_loc2_].clip_size == undefined)
            {
               param1[_loc2_].clip_size = 1;
            }
            this._itemDescriptors[param1[_loc2_].dictId] = param1[_loc2_];
            if(param1[_loc2_].item_properties == null)
            {
            }
            _loc2_++;
         }
      }
      
      public function getItemDescription(param1:uint) : Object
      {
         if(this._itemDescriptors[param1] == null)
         {
            stackTrace("Wrong dictId [" + param1 + "] in getItemDescription");
            return new Object();
         }
         return this._itemDescriptors[param1];
      }
   }
}

